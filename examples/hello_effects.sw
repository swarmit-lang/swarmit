module hello

def format_greeting(name: string, count: int) -> string
    requires count >= 0
    ensures len(result) > 0
{
    return "Hello, " + name + "! Count = " + string(count)
}

pub def main() uses [io, clock] {
    val msg = format_greeting("SwarmX", 42)
    println(msg)
    val ts = clock.now_ms()
    println("Timestamp (ms): " + string(ts))
}

test "greeting is pure and deterministic" {
    val g = format_greeting("LLM", 7)
    assert g == "Hello, LLM! Count = 7"
    assert len(g) == 21
    assert string(true) == "true"
    assert string(false) == "false"
}
