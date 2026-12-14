module math

pub def clamp(x, lo, hi: int) -> int
    requires lo <= hi
    ensures result >= lo and result <= hi
{
    if x < lo {
        return lo
    }
    if x > hi {
        return hi
    }
    return x
}

pub def factorial(n: int) -> int
    requires n >= 0 and n <= 20
    ensures result >= 1
{
    var acc = 1
    for i in 2..=n {
        acc *= i
    }
    return acc
}

pub def gcd(a, b: int) -> int
    requires a >= 0 and b >= 0
    ensures result >= 0
{
    var x = a
    var y = b
    while y != 0 {
        val tmp = x % y
        x = y
        y = tmp
    }
    return x
}

test "clamp enforces bounds" {
    assert clamp(5, 0, 10) == 5
    assert clamp(-4, 0, 10) == 0
    assert clamp(99, 0, 10) == 10
}

test "factorial computes correctly" {
    assert factorial(0) == 1
    assert factorial(1) == 1
    assert factorial(5) == 120
    assert factorial(10) == 3628800
}

test "gcd computes greatest common divisor" {
    assert gcd(48, 18) == 6
    assert gcd(17, 13) == 1
    assert gcd(0, 42) == 42
}
