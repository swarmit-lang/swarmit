module geometry

pub data Point {
    x: int
    y: int
}

pub data Rect {
    origin: Point
    width: int
    height: int
}

pub def make_rect(x, y, w, h: int) -> Rect
    requires w >= 0 and h >= 0
{
    return Rect {
        origin: Point { x: x, y: y },
        width: w,
        height: h,
    }
}

pub def area(r: Rect) -> int
    requires r.width >= 0 and r.height >= 0
    ensures result >= 0
{
    return r.width * r.height
}

pub def manhattan_distance(a, b: Point) -> int
    ensures result >= 0
{
    return abs(a.x - b.x) + abs(a.y - b.y)
}

test "rect area and origin" {
    val r = make_rect(2, 3, 10, 5)
    assert r.origin.x == 2
    assert r.origin.y == 3
    assert area(r) == 50
}

test "manhattan distance" {
    val p1 = Point { x: -3, y: 4 }
    val p2 = Point { x: 2, y: -1 }
    assert manhattan_distance(p1, p2) == 10
}
