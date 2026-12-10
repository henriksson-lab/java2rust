use translated::CoordMath;

fn main() {
    let cases = [
        [1, 1, 1, 1],
        [1, 100, 100, 170],
        [1, 100, 101, 170],
        [20, 40, 25, 30],
        [25, 30, 20, 40],
        [20, 19, 20, 25],
        [20, 15, 16, 18],
        [10, 20, 19, 18],
        [i32::MIN, i32::MAX, -1, 0],
        [i32::MAX, i32::MAX, i32::MIN, i32::MIN],
    ];
    for [start, end, start2, end2] in cases {
        let length = CoordMath::get_length(start, end);
        println!(
            "range={start},{end},{start2},{end2}|{length},{},{}|{},{},{}",
            CoordMath::get_start(end, length),
            CoordMath::get_end(start, length),
            CoordMath::overlaps(start, end, start2, end2),
            CoordMath::encloses(start, end, start2, end2),
            CoordMath::get_overlap(start, end, start2, end2)
        );
    }
    for [read_length, index] in [[100, 0], [100, 99], [0, 0], [7, -1], [10, i32::MAX]] {
        println!(
            "cycle={read_length},{index}|{},{}",
            CoordMath::get_cycle(false, read_length, index),
            CoordMath::get_cycle(true, read_length, index)
        );
    }
}
