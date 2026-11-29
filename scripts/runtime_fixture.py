"""Finite file inputs for paired callers; never executes production algorithms.

Caller must call observe after run_child has reaped each launch, and cleanup only
when all started children are reaped. Native main must consume the final
--java2rust-runtime-fixture-root=ABS argument and install java.io.tmpdir itself.
"""
import hashlib
import json
from pathlib import Path, PurePosixPath
import shutil
import stat


def digest(data):
    return hashlib.sha256(data).hexdigest()


def relative_name(value):
    if not isinstance(value, str):
        raise RuntimeError('Fixture path must be a UTF8 string')
    value.encode('utf-8', errors='strict')
    path = PurePosixPath(value)
    if (not value or '\\' in value or '\x00' in value or path.is_absolute()
            or any(part in ('', '.', '..') for part in value.split('/'))):
        raise RuntimeError('Unsafe fixture path')
    return value


def load_manifest(path):
    raw = Path(path).read_bytes()
    report = json.loads(raw.decode('utf-8'))
    if set(report) != {'version', 'files', 'absent'} or report['version'] != 1:
        raise RuntimeError('Unknown fixture manifest schema')
    if not isinstance(report['files'], list) or not isinstance(report['absent'], list):
        raise RuntimeError('Fixture files/absent must be lists')
    files = {}
    for row in report['files']:
        if not isinstance(row, dict) or set(row) != {'path', 'content_hex', 'sha256'}:
            raise RuntimeError('Invalid fixture file row')
        name = relative_name(row['path'])
        data = bytes.fromhex(row['content_hex'])
        if digest(data) != row['sha256'] or name in files:
            raise RuntimeError('Fixture content SHA mismatch or duplicate file')
        files[name] = data
    absent = [relative_name(name) for name in report['absent']]
    names = [*files, *absent]
    if len(names) != len(set(names)):
        raise RuntimeError('Duplicate fixture paths')
    for a in names:
        if any(b.startswith(a + '/') for b in names):
            raise RuntimeError('Fixture file/absence prefix conflict')
    return {'manifest_sha256': digest(raw), 'files': files, 'absent': absent}


class RuntimeFixture:
    def __init__(self, root, specification):
        self.root = Path(root).absolute()
        self.specification = specification
        # Parent belongs to the fresh runner output; refuse symlink components.
        if any(p.is_symlink() for p in [self.root.parent, *self.root.parent.parents]):
            raise RuntimeError('Fixture root parent is a symlink')
        self.root.mkdir(exist_ok=False)
        info = self.root.stat()
        self.identity = (info.st_dev, info.st_ino)
        self.events = []

    def _inventory(self):
        info = self.root.lstat()
        if not stat.S_ISDIR(info.st_mode) or (info.st_dev, info.st_ino) != self.identity:
            raise RuntimeError('Fixture root identity changed')
        inventory = {}
        for path in sorted(self.root.rglob('*')):
            info = path.lstat()
            name = path.relative_to(self.root).as_posix()
            if stat.S_ISDIR(info.st_mode):
                inventory[name] = {'kind': 'directory'}
            elif stat.S_ISREG(info.st_mode):
                raw = path.read_bytes()
                inventory[name] = {'kind': 'file', 'sha256': digest(raw), 'length': len(raw)}
            else:
                raise RuntimeError('Fixture contains symlink or special file: ' + name)
        return inventory

    def prepare(self, label):
        previous = self._inventory()
        # Never remove unknown files silently: only declared files/absence paths.
        allowed = set(self.specification['files']) | set(self.specification['absent'])
        allowed_dirs = {str(parent) for name in allowed for parent in PurePosixPath(name).parents if str(parent) != '.'}
        if set(previous) - allowed - allowed_dirs:
            raise RuntimeError('Unexpected fixture entries before reset')
        for name in allowed:
            path = self.root / name
            if path.exists():
                if not path.is_file():
                    raise RuntimeError('Expected fixture regular file: ' + name)
                path.unlink()
        for name, data in self.specification['files'].items():
            path = self.root / name
            path.parent.mkdir(parents=True, exist_ok=True)
            path.write_bytes(data)
        self.events.append({'phase': label + '-prepared', 'root': str(self.root),
                            'previous': previous, 'inventory': self._inventory(),
                            'absent': list(self.specification['absent'])})
        return self.events[-1]

    def observe(self, label):
        actual = self._inventory()
        self.events.append({'phase': label + '-reaped-observation', 'inventory': actual})
        expected = {name: {'kind': 'file', 'sha256': digest(data), 'length': len(data)}
                    for name, data in self.specification['files'].items()}
        expected_dirs = {str(parent) for name in expected for parent in PurePosixPath(name).parents if str(parent) != '.'}
        expected.update({name: {'kind': 'directory'} for name in expected_dirs})
        if actual != expected:
            raise RuntimeError('Runtime fixture mutated or absent path created')
        return self.events[-1]

    def cleanup(self, all_children_reaped):
        if not all_children_reaped:
            raise RuntimeError('Fixture cleanup forbidden before child reaping')
        inventory = self._inventory()
        self.events.append({'phase': 'cleanup', 'inventory': inventory})
        shutil.rmtree(self.root)


def launch_commands(java_command, native_command, root):
    """Return new commands; native caller must explicitly implement this argument."""
    root = str(Path(root).absolute())
    return ([java_command[0], '-Djava.io.tmpdir=' + root, *java_command[1:]],
            [*native_command, '--java2rust-runtime-fixture-root=' + root])


def run_observed_launch(fixture, label, launch, is_reaped, save, observation_errors):
    """Preserve launch failure; secondary fixture errors remain independently visible.

    is_reaped reads the maintained launcher's actual outcome. A successful launch
    with a mutated fixture fails observation; a failed launch keeps its original
    exception and outcome even when observation also fails.
    """
    if fixture:
        fixture.prepare(label)
        save()
    launch_failed = False
    try:
        return launch()
    except BaseException:
        launch_failed = True
        raise
    finally:
        if fixture and is_reaped():
            try:
                fixture.observe(label)
            except BaseException as error:
                observation_errors[label] = repr(error)
                if not launch_failed:
                    raise
            finally:
                save()
