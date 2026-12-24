use std::thread;
use std::time::{Duration, Instant};

use super::CodeValue::{List, Nothing, Number, Text, Truth};
use super::*;
use crate::random::Random;

const SMALL_STACK: usize = 512 * 1024;
const PICKER: &str = "\
def pick(chances, roll):
    # Walk along the chances until the roll is used up.
    for place in range(len(chances)):
        roll -= chances[place]
        if roll < 0:
            return place
    return len(chances) - 1
";

fn numbers(numbers: &[f64]) -> CodeValue {
    List(numbers.iter().copied().map(Number).collect())
}

fn run(code: &str, inputs: &[CodeValue]) -> Result<CodeValue, String> {
    Program::parse(code)
        .and_then(|program| program.call("f", inputs))
        .map_err(|mistake| mistake.to_string())
}

fn stopped(code: &str) -> String {
    let code = code.to_owned();
    let on_small_stack = thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(move || {
            let start = Instant::now();
            let result = run(&code, &[]);
            (result, start.elapsed())
        });
    let (result, time) = on_small_stack.unwrap().join().unwrap();
    assert!(time < Duration::from_secs(1), "it took {time:?}");
    result.unwrap_err()
}

#[test]
fn a_function_works_on_the_given_values() {
    let program = Program::parse(PICKER).unwrap();
    let chances = numbers(&[0.2, 0.0, 0.5, 0.3]);
    for (roll, place) in [(0.0, 0.0), (0.1, 0.0), (0.2, 2.0), (0.69, 2.0), (0.71, 3.0)] {
        let picked = program.call("pick", &[chances.clone(), Number(roll)]);
        assert_eq!(picked, Ok(Number(place)), "{roll}");
    }
}

#[test]
fn values_come_back_the_way_they_went_in() {
    let value = List(vec![
        Nothing,
        Truth(true),
        Number(-0.5),
        Text("é b".to_owned()),
        numbers(&[1.0, 2.0]),
    ]);
    let code = "def f(value):\n    return value";
    assert_eq!(run(code, std::slice::from_ref(&value)), Ok(value));
    assert_eq!(run("def f():\n    pass", &[]), Ok(Nothing));
}

#[test]
fn expressions_mean_what_they_mean_in_python() {
    for (expression, expected) in [
        ("2 + 3 * 4 - 1", Number(13.0)),
        ("(2 + 3) * 4", Number(20.0)),
        ("-2 ** 2", Number(-4.0)),
        ("2 ** 3 ** 2", Number(512.0)),
        ("2 ** -1", Number(0.5)),
        ("7 // 2", Number(3.0)),
        ("-7 // 2", Number(-4.0)),
        ("1 // 0.1", Number(9.0)),
        ("-7 % 3", Number(2.0)),
        ("7 % -3", Number(-2.0)),
        ("8 - 3 - 2", Number(3.0)),
        ("1e-3 + .5", Number(0.501)),
        ("1 < 2 < 3", Truth(true)),
        ("3 > 2 > 2", Truth(false)),
        ("not 1 == 2", Truth(true)),
        ("0 or 'a'", Text("a".to_owned())),
        ("[] and missing", List(vec![])),
        ("True or False and False", Truth(true)),
        ("0 == False and True == 1 and 1 in [True]", Truth(true)),
        ("2 == True or 0 != False", Truth(false)),
        ("'ab' + 'c' * 2", Text("abcc".to_owned())),
        ("2 * [0, 1]", numbers(&[0.0, 1.0, 0.0, 1.0])),
        ("[1] * -1", List(vec![])),
        ("[] * 10 ** 12", List(vec![])),
        ("[1, 2] + [3]", numbers(&[1.0, 2.0, 3.0])),
        ("[1, [2, 'a']] == [1, [2, 'a']]", Truth(true)),
        ("[1, 2] != [1]", Truth(true)),
        ("'b' in 'abc'", Truth(true)),
        ("'ca' in 'abc'", Truth(false)),
        ("'' in ''", Truth(true)),
        ("4 not in [1, 2]", Truth(true)),
        ("'abc' < 'abd'", Truth(true)),
        ("[1, 2, 3][-1]", Number(3.0)),
        ("'abc'[1]", Text("b".to_owned())),
        ("[1, 2, 3][1:] + [4]", numbers(&[2.0, 3.0, 4.0])),
        ("'abcd'[-3:-1]", Text("bc".to_owned())),
        ("[1, 2][5:]", List(vec![])),
        ("[1, 2, 3][2:1]", List(vec![])),
        ("'abc'[:]", Text("abc".to_owned())),
        ("range(3)", numbers(&[0.0, 1.0, 2.0])),
        ("range(5, 0, -2)", numbers(&[5.0, 3.0, 1.0])),
        ("range(2, 0)", List(vec![])),
        ("len('é b')", Number(3.0)),
        ("sum([0.5, 1, 2])", Number(3.5)),
        ("max([1, 5, 3]) - min(4, 2)", Number(3.0)),
        ("max('a', 'c', 'b')", Text("c".to_owned())),
        ("abs(-3) + int(-2.5)", Number(1.0)),
        ("'it\\'s\\n'", Text("it's\n".to_owned())),
        (
            "enumerate('a')",
            List(vec![List(vec![Number(0.0), Text("a".to_owned())])]),
        ),
    ] {
        let code = format!("def f():\n    return {expression}");
        assert_eq!(run(&code, &[]), Ok(expected), "{expression}");
    }
}

#[test]
fn statements_do_what_they_do_in_python() {
    for (body, expected) in [
        (
            "\ttotal = 0\n\n\tfor n in range(10):\n\t\tif n == 2:\n\t\t\tcontinue\n\t\telif n > 4:\n\t\t\tbreak\n\t\telse:\n\t\t\ttotal += n\n\treturn total",
            Number(8.0),
        ),
        (
            "    n = 100\n    while n > 10:\n        n //= 3\n    return n",
            Number(3.0),
        ),
        (
            "    while True:\n        for n in [1, 2]:\n            break\n        return n",
            Number(1.0),
        ),
        (
            "    a = [1, 2]\n    b = a\n    b += [3]\n    b.append(4)\n    a[0] = 5\n    a[-1] *= 2\n    return b",
            numbers(&[5.0, 2.0, 3.0, 8.0]),
        ),
        (
            "    a = [1]\n    b = a\n    b = b + [2]\n    return a",
            numbers(&[1.0]),
        ),
        (
            "    a, b = 1, 2\n    a, b = b, a\n    return a, b",
            numbers(&[2.0, 1.0]),
        ),
        (
            "    best = 0\n    for place, n in enumerate([3, 9, 4]):\n        if n > 8:\n            best = place\n    return best",
            Number(1.0),
        ),
        (
            "    sum = 0  # a name may match a function\n    for n in [\n        1,\n        2,\n    ]:\n        sum += n\n    return sum",
            Number(3.0),
        ),
        (
            "    return g(4) + g(1)\n\ndef g(n):\n    if n == 0:\n        return 0\n    return n + g(n - 1)",
            Number(11.0),
        ),
    ] {
        let code = format!("def f():\n{body}\n");
        assert_eq!(run(&code, &[]), Ok(expected), "{code}");
    }
}

#[test]
fn code_that_never_ends_is_stopped() {
    for (code, expected) in [
        (
            "def f():\n    n = 0\n    while True:\n        n = 1",
            "Line 3: This loop had started round",
        ),
        (
            "def f():\n    while True:\n        for n in [1, 2]:\n            pass",
            "Line 2: This loop had started round",
        ),
        (
            "def f():\n    for a in range(3):\n        while True:\n            pass",
            "Line 3: This loop had started round",
        ),
        (
            "def f():\n    for a in range(100000):\n        for b in range(100000):\n            pass",
            "Line 3: The code was still running here after 1,000,000 steps, so it was stopped.",
        ),
        (
            "def f():\n    for a in range(90000):\n        for b in range(50):\n            pass",
            "Line 2: This loop had started round",
        ),
        (
            "def f():\n    a = [1]\n    for b in a:\n        a.append(b)",
            "Line 4: This would make a list with 100,001 places.",
        ),
        (
            "def f():\n    return g(40)\ndef g(n):\n    if n < 2:\n        return n\n    return g(n - 1) + g(n - 2)",
            "The code was still running here after 1,000,000 steps, so it was stopped.",
        ),
    ] {
        let message = stopped(code);
        assert!(message.contains(expected), "{message}");
    }
}

#[test]
fn functions_that_call_themselves_forever_are_stopped() {
    let nested = format!("{}f(){}", "[".repeat(50), "]".repeat(50));
    for (code, line) in [
        ("def f():\n    return f()", 2),
        ("def f():\n    g()\ndef g():\n    if True:\n        f()", 0),
        (&format!("def f():\n    return {nested}"), 2),
    ] {
        let message = stopped(code);
        assert!(
            message.contains("Functions kept calling functions until"),
            "{message}"
        );
        assert!(
            line == 0 || message.starts_with(&format!("Line {line}: ")),
            "{message}"
        );
    }
}

struct Echo;

impl Supplier for Echo {
    fn functions(&self) -> &'static [Supplied] {
        &[
            Supplied {
                name: "echo",
                inputs: 1,
            },
            Supplied {
                name: "news",
                inputs: 0,
            },
        ]
    }

    fn call(&mut self, name: &str, inputs: &[CodeValue]) -> Result<Answer, String> {
        match inputs {
            [Text(text)] => Err(format!("No {text} here.")),
            [List(_)] => Program::parse("def f():\n    return f()")
                .and_then(|program| program.call_and_count("f", &[]))
                .map_err(|mistake| mistake.to_string()),
            [value] => Ok(Answer {
                value: value.clone(),
                steps: 400_000,
            }),
            _ => Ok(Answer {
                value: Text(name.to_owned()),
                steps: 0,
            }),
        }
    }
}

fn run_with_echo(code: &str) -> Result<CodeValue, String> {
    let program = Program::parse(code).unwrap();
    let answer = program.call_with("f", &[], &mut Echo);
    answer
        .map(|answer| answer.value)
        .map_err(|mistake| mistake.to_string())
}

#[test]
fn supplied_functions_are_called_like_built_in_ones() {
    for (body, expected) in [
        ("return echo(2) + 1", Ok(Number(3.0))),
        (
            "news = news()\n    return news",
            Ok(Text("news".to_owned())),
        ),
        ("return echo('cake')", Err("Line 2: No cake here.")),
        (
            "return echo()",
            Err("Line 2: “echo” takes 1 value, but it is given no values."),
        ),
        (
            "return news",
            Err("Line 2: “news” is a function. To use it, put brackets after it, like “news()”."),
        ),
        (
            "return ech(1)",
            Err(
                "Line 2: There is no function called “ech”. Besides your own, there are echo, news, abs, enumerate, int, len, max, min, range and sum.",
            ),
        ),
        (
            "while True:\n        echo(1)",
            Err(
                "Line 3: The code was still running here after 1,000,000 steps, so it was stopped.",
            ),
        ),
    ] {
        let result = run_with_echo(&format!("def f():\n    {body}"));
        assert_eq!(result, expected.map_err(str::to_owned), "{body}");
    }
    let own = "def f():\n    return echo(1)\ndef echo(n):\n    return n + 1";
    assert_eq!(run_with_echo(own), Ok(Number(2.0)));
}

#[test]
fn code_that_runs_deep_inside_deep_code_is_stopped() {
    let deep = "def f():\n    return g(48)\ndef g(n):\n    if n > 0:\n        return g(n - 1)\n    return echo([n])";
    let on_small_stack = thread::Builder::new()
        .stack_size(SMALL_STACK)
        .spawn(move || run_with_echo(deep));
    let message = on_small_stack.unwrap().join().unwrap().unwrap_err();
    assert!(
        message.contains("Functions kept calling functions until"),
        "{message}"
    );
    assert!(message.starts_with("Line 6: Line 2: "), "{message}");
}

#[test]
fn huge_values_are_refused_before_they_are_made() {
    for (body, expected) in [
        (
            "return [0] * 1000000000",
            "Line 2: This would make a list with 1,000,000,000 places. The most is 100,000.",
        ),
        (
            "return range(10 ** 9)",
            "Line 2: This would make a list with 1,000,000,000 places.",
        ),
        (
            "return range(10 ** 300)",
            "Line 2: This would make a list with far too many places.",
        ),
        (
            "return ('a' * 100000) * 2000000",
            "Line 2: This would make text with 200,000,000,000 letters. The most is 100,000.",
        ),
        (
            "a = [0]\n    while True:\n        a = a + a",
            "Line 4: This would make a list with 131,072 places.",
        ),
        (
            "a = [0]\n    while True:\n        a += a",
            "Line 4: This would make a list with 131,072 places.",
        ),
        (
            "a = 'a'\n    while True:\n        a += a",
            "Line 4: This would make text with 131,072 letters.",
        ),
        (
            "return 10 ** 10 ** 9",
            "Line 2: The result is too big to work with.",
        ),
        (
            "a = 2\n    while True:\n        a *= a",
            "Line 4: The result is too big to work with.",
        ),
        (
            "a = []\n    while True:\n        a = [a]",
            "Line 3: This loop had started round",
        ),
        (
            "a = []\n    a.append(a)\n    return a",
            "Line 1: This list has lists inside lists, more than 20 deep.",
        ),
        (
            "a = []\n    a.append(a)\n    b = []\n    b.append(b)\n    return a == b",
            "Line 6: This list has lists inside lists",
        ),
        (
            "a = []\n    for n in range(19):\n        a = [a, a, a, a]\n    return a",
            "Line 1: The code was still running here",
        ),
        (
            "a = 'a' * 90000\n    while True:\n        b = a[1:]",
            "The code was still running here",
        ),
    ] {
        let message = stopped(&format!("def f():\n    {body}"));
        assert!(message.contains(expected), "{message}");
    }
}

#[test]
fn deeply_nested_code_is_refused() {
    let many = 100_000;
    let ifs: String = (1..500)
        .map(|level| format!("{}if 1:\n", " ".repeat(level)))
        .collect();
    for code in [
        format!(
            "def f():\n return {}1{}",
            "(".repeat(many),
            ")".repeat(many)
        ),
        format!(
            "def f():\n return {}1{}",
            "[".repeat(many),
            "]".repeat(many)
        ),
        format!("def f():\n return {}1", "-".repeat(many)),
        format!("def f():\n return {}1", "not ".repeat(many)),
        format!("def f():\n return 1{}", " + 1".repeat(many)),
        format!("def f():\n return 1{}", " ** 1".repeat(many)),
        format!("def f():\n return 1{}", " or 1".repeat(many)),
        format!("def f():\n return a{}", "[0]".repeat(many)),
        format!("def f():\n{ifs}{}pass", " ".repeat(500)),
    ] {
        let message = stopped(&code);
        assert!(
            message.contains("too many pieces inside each other"),
            "{message}"
        );
    }
}

#[test]
fn a_mistake_in_the_code_names_its_line() {
    for (code, expected) in [
        ("x = 1", "Line 1: Code has to be inside a function"),
        (
            "\n  def f():\n    pass",
            "Line 2: This line shouldn’t be indented.",
        ),
        (
            "def f()\n    pass",
            "Line 1: There should be a “:” at the end of the “def” line, but here is the end of the line.",
        ),
        (
            "def f():\nreturn 1",
            "Line 2: The lines that belong to “def” have to start with more space than it does.",
        ),
        (
            "def f():\n    if 1:\n        pass\n      pass",
            "Line 4: The space at the start of this line doesn’t line up",
        ),
        (
            "def f():\n    a = 1\n      b = 2",
            "Line 3: This line is indented further than it should be.",
        ),
        (
            "def f(a):\n    if a = 1:\n        pass",
            "Line 2: One “=” stores a value. To compare two values, write “==”.",
        ),
        (
            "def f():\n    if 1: return 2",
            "Line 2: What comes after “:” has to go on a line of its own.",
        ),
        (
            "def f():\n    return (1 +\n\n        2",
            "Line 2: The bracket “(” is opened here but never closed.",
        ),
        (
            "def f():\n    return 1)",
            "Line 2: This “)” closes a bracket that was never opened.",
        ),
        (
            "def f():\n    return [1)",
            "Line 2: “[” has to be closed with “]”, not with “)”.",
        ),
        (
            "def f():\n    return 'a",
            "Line 2: This text is missing its closing quote (').",
        ),
        (
            "def f():\n    return “a”",
            "Line 2: Text needs straight quotes",
        ),
        (
            "def f():\n    return 1 +",
            "Line 2: There should be a value before the end of the line.",
        ),
        ("def f():\n    return 2x", "Line 2: “2x” isn’t a number"),
        (
            "def f():\n    return 1 2",
            "Line 2: The line should end before “2”.",
        ),
        (
            "def f():\n    else:\n        pass",
            "Line 2: “else” needs an “if” above it",
        ),
        (
            "def f():\n    break",
            "Line 2: “break” only works inside a loop.",
        ),
        (
            "def f():\n    1 = 2",
            "Line 2: Only a name or a place in a list can go before “=”.",
        ),
        (
            "def f():\n    return [n for n in [1]]",
            "Line 2: A “for” inside brackets isn’t available.",
        ),
        (
            "def f():\n    return {}",
            "Line 2: “{” can’t be used in this code.",
        ),
        (
            "def f():\n    return f'a'",
            "Line 2: Remove the “f” right before the quote.",
        ),
        (
            "def f():\n    pass\ndef f():\n    pass",
            "Line 3: There is already a function called “f” further up.",
        ),
        (
            "def f():\n    try:\n        pass",
            "Line 2: “try” isn’t part of this small language.",
        ),
        (
            "",
            "There is no function called “f”. Start one with “def f”.",
        ),
    ] {
        let message = run(code, &[]).unwrap_err();
        assert!(message.starts_with(expected), "{message}");
    }
}

#[test]
fn a_mistake_while_running_names_its_line() {
    for (body, expected) in [
        (
            "a = 1\n    return a + b",
            "Line 3: Nothing is stored under the name “b” yet.",
        ),
        ("return len", "Line 2: “len” is a function."),
        (
            "a = [1]\n    return a(0)",
            "Line 3: “a” is a value, not a function.",
        ),
        (
            "return 1 / 0",
            "Line 2: This divides by 0, which has no answer.",
        ),
        ("return 0 ** -1", "Line 2: This divides by 0"),
        (
            "return (-1) ** 0.5",
            "Line 2: A number below 0 can’t be raised",
        ),
        (
            "return 1 + 'a'",
            "Line 2: “+” doesn’t work between a number and text.",
        ),
        (
            "return 1 < 'a'",
            "Line 2: There is no bigger or smaller between a number and text.",
        ),
        (
            "return -[1]",
            "Line 2: “-” needs a number after it, but this is a list.",
        ),
        (
            "[n] = [5]\n    return n",
            "Line 2: Only a name or a place in a list can go before “=”.",
        ),
        (
            "return [1, 2, 3][3]",
            "Line 2: This list has 3 places, numbered 0 to 2, so it has no place 3.",
        ),
        (
            "return [1, 2, 3][-4]",
            "Line 2: This list has 3 places, numbered 0 to 2, so it has no place −4.",
        ),
        (
            "return [][0]",
            "Line 2: This list is empty, so it has no place 0.",
        ),
        (
            "return [1, 2][0.5]",
            "Line 2: A place has to be a whole number, but this is 0.5.",
        ),
        (
            "a = 'abc'\n    a[0] = 'b'",
            "Line 3: Only a list has places to store values in, but this is text.",
        ),
        (
            "for n in 3:\n        pass",
            "Line 2: “for” can’t go through a number.",
        ),
        (
            "a, b = [1, 2, 3]",
            "Line 2: There are 2 names here for a list with 3 values.",
        ),
        (
            "return max([])",
            "Line 2: “max” can’t choose from an empty list.",
        ),
        (
            "return sum([1, 'a'])",
            "Line 2: “sum” only adds numbers, but this list holds text.",
        ),
        (
            "return range(1.5)",
            "Line 2: “range” only counts in whole numbers, but it is given 1.5.",
        ),
        (
            "return range(1, 5, 0)",
            "Line 2: “range” can’t count in steps of 0.",
        ),
        (
            "return len(1)",
            "Line 2: “len” needs one list or text, but it is given a number.",
        ),
        (
            "return f(1)",
            "Line 2: “f” takes no values, but it is given 1 value.",
        ),
        (
            "return [\n        1,\n        1 / 0,\n    ]",
            "Line 4: This divides by 0",
        ),
        (
            "return g()\ndef g():\n    return 1 / 0",
            "Line 4: This divides by 0",
        ),
    ] {
        let message = run(&format!("def f():\n    {body}"), &[]).unwrap_err();
        assert!(message.starts_with(expected), "{message}");
    }
}

#[test]
fn code_cannot_reach_files_or_other_code() {
    for (body, expected) in [
        (
            "import os",
            "Line 2: “import” isn’t available, because this code can’t load other code.",
        ),
        ("from os import path", "Line 2: “from” isn’t available"),
        (
            "return open('a')",
            "Line 2: There is no function called “open”. Besides your own, there are abs, enumerate, int, len, max, min, range and sum.",
        ),
        (
            "return eval('1')",
            "Line 2: There is no function called “eval”.",
        ),
        (
            "return __import__('os')",
            "Line 2: There is no function called “__import__”.",
        ),
        (
            "return 'a'.__class__",
            "Line 2: “.__class__” isn’t available.",
        ),
    ] {
        let message = run(&format!("def f():\n    {body}"), &[]).unwrap_err();
        assert!(message.starts_with(expected), "{message}");
    }
}

#[test]
fn scrambled_code_never_breaks_the_game() {
    let pieces = [
        "a",
        "b",
        "f",
        "0",
        "1",
        "-1",
        "2.5",
        "'ab'",
        "[",
        "]",
        "(",
        ")",
        ",",
        ":",
        "+",
        "-",
        "*",
        "/",
        "//",
        "%",
        "**",
        "=",
        "+=",
        "==",
        "<",
        " in ",
        " not ",
        " and ",
        " or ",
        "len(",
        "range(",
        "enumerate(",
        "max(",
        "sum(",
        ".append(",
        "[a, b]",
        "a[0]",
        "[1:]",
        "\n ",
        "\n  ",
        "\n for a in b:\n  ",
        "\n while a:\n  ",
        "\n if a:\n  ",
        "\n a = ",
        "\n b = ",
        "\n return ",
    ];
    let mut random = Random::from_seed(1);
    let mut finished = 0;
    for _ in 0..20_000 {
        let mut code = "def f(a, b):\n a = ".to_owned();
        for _ in 0..(1.0 + random.unit() * 12.0) as usize {
            code.push_str(pieces[(random.unit() * pieces.len() as f64) as usize]);
        }
        let inputs = [numbers(&[1.0, 2.0]), Text("abc".to_owned())];
        finished += usize::from(run(&code, &inputs).is_ok());
    }
    assert!(finished > 200, "only {finished} ran to the end");
}
