mod native_byte_buffer_original_probe {
    use super::*;
    use std::sync::{Arc, Mutex};

    fn heap() -> (JavaNioByteBuffer, Arc<Mutex<Vec<i8>>>) {
        let raw = Arc::new(Mutex::new(vec![3, 0, -128, -1, 127, 4]));
        let buffer = JavaNioByteBuffer::wrap(Some(&raw)).unwrap();
        buffer.set_position(1).unwrap();
        buffer.set_limit(5).unwrap();
        (buffer, raw)
    }
    fn direct() -> JavaNioByteBuffer {
        let buffer = JavaNioByteBuffer::allocate_direct(8).unwrap();
        buffer.put_int(0x030080ff).unwrap();
        buffer.put_int(0x7f040506).unwrap();
        buffer.set_position(1).unwrap();
        buffer.set_limit(5).unwrap();
        buffer
    }
    fn identity(buffer: &JavaNioByteBuffer) -> *const () {
        JavaReferenceIdentity::java_reference_identity(buffer)
    }
    fn text(buffer: &JavaNioByteBuffer) -> String {
        String::from_utf16(&buffer.java_object_to_string_utf16()).unwrap()
    }

    #[test]
    fn flip_returns_original_reference_and_resets_cursor_for_readonly_views_too() {
        let (heap, raw) = heap();
        let direct = direct();
        let heap_readonly = heap.as_read_only_buffer();
        let direct_readonly = direct.as_read_only_buffer();
        for buffer in [&heap, &direct, &heap_readonly, &direct_readonly] {
            buffer.set_position(3).unwrap();
            buffer.set_limit(4).unwrap();
            let original = buffer.java_original_reference();
            let duplicate = buffer.duplicate();
            assert_eq!(
                (original.position(), original.limit(), original.remaining()),
                (3, 4, 1)
            );
            let capacity = buffer.capacity();
            let flipped = buffer.flip();
            assert_eq!(identity(&flipped), identity(buffer));
            assert_eq!(
                (flipped.position(), flipped.limit(), flipped.remaining()),
                (0, 3, 3)
            );
            assert_eq!(
                (original.position(), original.limit(), original.remaining()),
                (0, 3, 3)
            );
            assert_eq!(flipped.capacity(), capacity);
            assert_eq!(
                (
                    duplicate.position(),
                    duplicate.limit(),
                    duplicate.remaining()
                ),
                (3, 4, 1)
            );
            // A second flip uses the current zero position, not the old limit.
            let empty = flipped.flip();
            assert_eq!(identity(&empty), identity(buffer));
            assert_eq!(
                (buffer.position(), buffer.limit(), buffer.remaining()),
                (0, 0, 0)
            );
        }
        assert_eq!(raw.lock().unwrap().as_slice(), &[3, 0, -128, -1, 127, 4]);
    }

    #[test]
    fn original_copies_retain_identity_and_new_views_retain_only_backing() {
        let (buffer, raw) = heap();
        let original = buffer.java_original_reference();
        let synchronized = buffer.java_sync_original_reference();
        assert_eq!(identity(&buffer), identity(&original));
        assert_eq!(identity(&buffer), identity(&synchronized));
        let duplicate = buffer.duplicate();
        let slice = buffer.slice();
        let readonly = buffer.as_read_only_buffer();
        for view in [&duplicate, &slice, &readonly] {
            assert_ne!(identity(&buffer), identity(view));
            assert!(buffer.java_object_equals(Some(view)));
        }
        synchronized.set_position(2).unwrap();
        assert_eq!(original.position(), 2);
        assert_eq!(duplicate.position(), 1);
        assert_eq!(slice.position(), 0);
        assert_eq!(readonly.position(), 1);
        raw.lock().unwrap()[2] = 9;
        let expected =
            JavaNioByteBuffer::wrap(Some(&Arc::new(Mutex::new(vec![0, 9, -1, 127])))).unwrap();
        assert!(duplicate.java_object_equals(Some(&expected)));
        assert!(slice.java_object_equals(Some(&expected)));
        assert!(readonly.java_object_equals(Some(&expected)));
    }

    #[test]
    fn signed_remaining_content_hashes_cross_kinds_and_observes_live_changes() {
        let (heap, raw) = heap();
        let direct = direct();
        let heap_readonly = heap.as_read_only_buffer();
        let direct_readonly = direct.as_read_only_buffer();
        for left in [&heap, &direct, &heap_readonly, &direct_readonly] {
            assert!(!left.java_object_equals(None));
            assert!(left.java_object_equals(Some(left)));
            for right in [&heap, &direct, &heap_readonly, &direct_readonly] {
                assert!(left.java_object_equals(Some(right)));
            }
            // Fixed independently observed JDK19 values, including signed-byte
            // extension and reverse traversal; not a second hash algorithm.
            assert_eq!(left.java_object_hash_code(), 4702049);
            assert_eq!((left.position(), left.limit()), (1, 5));
        }
        heap.set_position(2).unwrap();
        assert_eq!(heap.java_object_hash_code(), 151679);
        assert!(!heap.java_object_equals(Some(&direct)));
        raw.lock().unwrap()[2] = 1;
        assert_eq!(heap.java_object_hash_code(), 151808);
        heap.set_position(5).unwrap();
        direct.set_position(5).unwrap();
        assert!(heap.java_object_equals(Some(&direct)));
        assert_eq!(heap.java_object_hash_code(), 1);
        assert_eq!(direct.java_object_hash_code(), 1);
        assert_eq!((heap.position(), heap.limit()), (5, 5));
        assert_eq!(raw.lock().unwrap().as_slice(), &[3, 0, 1, -1, 127, 4]);
    }

    #[test]
    fn live_text_and_complete_finite_ancestry_preserve_four_runtime_kinds() {
        let (heap, _) = heap();
        let direct = direct();
        let heap_readonly = heap.as_read_only_buffer();
        let direct_readonly = direct.as_read_only_buffer();
        for (buffer, class, capacity, extra) in [
            (&heap, "java.nio.HeapByteBuffer", 6, &[][..]),
            (
                &heap_readonly,
                "java.nio.HeapByteBufferR",
                6,
                &["java.nio.HeapByteBuffer"][..],
            ),
            (
                &direct,
                "java.nio.DirectByteBuffer",
                8,
                &["java.nio.MappedByteBuffer", "sun.nio.ch.DirectBuffer"][..],
            ),
            (
                &direct_readonly,
                "java.nio.DirectByteBufferR",
                8,
                &[
                    "java.nio.DirectByteBuffer",
                    "java.nio.MappedByteBuffer",
                    "sun.nio.ch.DirectBuffer",
                ][..],
            ),
        ] {
            assert_eq!(buffer.java_original_class_name(), class);
            assert_eq!(buffer.runtime_class_name(), class);
            let parents = buffer.java_original_class_parents();
            for parent in [
                "java.lang.Comparable",
                "java.lang.Object",
                "java.nio.Buffer",
                "java.nio.ByteBuffer",
            ] {
                assert!(parents.contains(&parent));
            }
            assert_eq!(parents.len(), 4 + extra.len());
            for parent in extra {
                assert!(parents.contains(parent));
            }
            assert_eq!(text(buffer), format!("{class}[pos=1 lim=5 cap={capacity}]"));
            buffer.set_position(2).unwrap();
            buffer.set_limit(4).unwrap();
            assert_eq!(text(buffer), format!("{class}[pos=2 lim=4 cap={capacity}]"));
            assert_eq!(buffer.to_string(), text(buffer));
            assert_eq!((buffer.position(), buffer.limit()), (2, 4));
        }
    }
}
