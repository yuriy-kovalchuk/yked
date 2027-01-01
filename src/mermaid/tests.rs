use super::*;

const COLORS: Colors = {
    let (dark, light) = (Rgb(30, 31, 34), Rgb(220, 221, 225));
    Colors {
        background: dark,
        text: light,
        line: light,
        node: dark,
        node_line: light,
        group: dark,
        group_line: light,
        note: dark,
        note_line: light,
    }
};

const FLOWCHART: &str = "---\ntitle: Ship it\n---\nflowchart LR\n\
    a([Start]) -- go --> b{OK?} & c[(Store)]\nsubgraph one [Group]\ndirection TB\n\
    d@{ shape: doc, label: \"`**x**`\" } -.-> e((e))\nend\nb ==>|yes| one\nb --> b\n\
    classDef hot fill:#f96,stroke:#333\nclass d hot";
const SEQUENCE: &str = "sequenceDiagram\nautonumber\nactor A as Ann\ncreate participant B\n\
    A->>+B: hi<br/>there\nalt good\nB-->>-A: ok\nelse bad\nNote over A,B: #9829;\nend\n\
    rect rgb(1, 2, 3)\nA-)A: self\nend\ndestroy B\nA-xB: bye";

#[test]
fn a_drawing_is_well_formed_and_has_its_words() {
    for (text, words) in [
        (FLOWCHART, &["Ship it", "Start", "Group", "yes"][..]),
        (SEQUENCE, &["Ann", "there", "[good]", "self", "bye"]),
    ] {
        let drawing = draw(text, &COLORS).unwrap();
        assert!(drawing.width > 50.0 && drawing.height > 50.0);
        let tree = resvg::usvg::roxmltree::Document::parse(&drawing.svg).unwrap();
        let texts: Vec<&str> = tree
            .descendants()
            .filter(|node| node.is_text())
            .filter_map(|node| node.text())
            .collect();
        for word in words {
            assert!(texts.contains(word), "{word} in {texts:?}");
        }
        assert!(!drawing.svg.contains("NaN") && !drawing.svg.contains("inf"));
    }
}

#[test]
fn a_type_that_is_not_drawn_says_so() {
    for text in ["", "pie\n\"a\": 1", "nonsense"] {
        assert_eq!(draw(text, &COLORS), Err(Error::Unsupported), "{text}");
    }
}

#[test]
fn nothing_typed_halfway_breaks_it() {
    // as it is while somebody types, and with any one char missing
    for text in [FLOWCHART, SEQUENCE] {
        for (at, c) in text.char_indices() {
            let _ = draw(&text[..at], &COLORS);
            let without = format!("{}{}", &text[..at], &text[at + c.len_utf8()..]);
            let _ = draw(&without, &COLORS);
        }
    }
}

#[test]
fn a_huge_diagram_is_refused() {
    let nodes: String = (0..5000)
        .map(|n| format!("n{n} --> n{}\n", n + 1))
        .collect();
    assert_eq!(
        draw(&format!("graph\n{nodes}"), &COLORS),
        Err(Error::TooLarge)
    );
}

fn svg(text: &str) -> String {
    draw(text, &COLORS).unwrap().svg
}

/// The words of a drawing, in the order they are drawn.
fn words(svg: &str) -> Vec<String> {
    let tree = resvg::usvg::roxmltree::Document::parse(svg).unwrap();
    let texts = tree.descendants().filter(|node| node.has_tag_name("text"));
    texts
        .map(|text| {
            text.descendants()
                .filter(|node| node.is_text())
                .filter_map(|node| node.text())
                .collect()
        })
        .collect()
}

/// How far right the drawing goes, and how far its words do.
fn right_edges(text: &str) -> (f32, f32) {
    let drawing = draw(text, &COLORS).unwrap();
    let tree = resvg::usvg::roxmltree::Document::parse(&drawing.svg).unwrap();
    let number = |node: resvg::usvg::roxmltree::Node, name| -> f32 {
        node.attribute(name)
            .and_then(|value| value.parse().ok())
            .unwrap_or(0.0)
    };
    let view = tree
        .root_element()
        .attribute("viewBox")
        .unwrap()
        .to_string();
    let left: f32 = view.split(' ').next().unwrap().parse().unwrap();
    let ends = tree
        .descendants()
        .filter(|node| node.has_tag_name("text"))
        .map(|node| {
            let words: String = node
                .descendants()
                .filter(|inner| inner.is_text())
                .filter_map(|inner| inner.text())
                .collect();
            number(node, "x") + label::text_width(&words, false) / 2.0
        });
    (left + drawing.width, ends.fold(0.0, f32::max))
}

#[test]
fn a_link_leads_into_an_empty_subgraph_in_an_empty_one() {
    let svg = svg("flowchart TD\nsubgraph Outer\nsubgraph Inner\nend\nend\nX --> Inner");
    assert_eq!(words(&svg).len(), 3);
}

#[test]
fn many_nodes_joined_to_many_are_refused_before_they_are_joined() {
    let side = |name: &str| vec![name; 10_000].join(" & ");
    let text = format!("flowchart TD\n{} --> {}", side("A"), side("B"));
    assert_eq!(draw(&text, &COLORS), Err(Error::TooLarge));
}

#[test]
fn links_between_large_subgraphs_take_no_time() {
    let group = |name: &str| {
        let nodes: String = (0..290).map(|n| format!("{name}{n}\n")).collect();
        format!("subgraph {name}\n{nodes}end\n")
    };
    let links = "G --> H\n".repeat(1000);
    let text = format!("flowchart TD\n{}{}{links}", group("G"), group("H"));
    let start = std::time::Instant::now();
    let _ = draw(&text, &COLORS);
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}

#[test]
fn subgraphs_count_and_nest_only_so_deep() {
    let text = |count: usize| {
        let open: String = (0..count).map(|n| format!("subgraph G{n}\n")).collect();
        format!("flowchart TD\n{open}{}", "end\n".repeat(count))
    };
    assert!(draw(&text(10), &COLORS).is_ok());
    assert_eq!(draw(&text(2000), &COLORS), Err(Error::TooLarge));
}

#[test]
fn a_very_long_link_past_many_subgraphs_takes_no_time() {
    let groups: String = (0..200)
        .map(|n| format!("subgraph G{n}\nX{n}\nY{n}\nend\nA --> Y{n}\nX{n} --> B\n"))
        .collect();
    let text = format!("flowchart TD\nA {}> B\n{groups}", "-".repeat(5001));
    let start = std::time::Instant::now();
    let _ = draw(&text, &COLORS);
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}

#[test]
fn a_long_label_on_many_links_takes_no_time() {
    let side = |name: &str, count: usize| {
        let names: Vec<String> = (0..count).map(|n| format!("{name}{n}")).collect();
        names.join(" & ")
    };
    let label = "<>".repeat(20_000);
    let text = format!(
        "flowchart TD\n{} -->|{label}| {}",
        side("a", 30),
        side("b", 40)
    );
    let start = std::time::Instant::now();
    let _ = draw(&text, &COLORS);
    assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
}

#[test]
fn characters_xml_has_no_place_for_are_left_out() {
    let svg = svg("flowchart TD\nA[\"#65535; \u{fffe}v1\"]");
    assert!(words(&svg)[0].contains("v1"));
}

#[test]
fn a_semicolon_ends_a_message_but_not_one_of_a_character() {
    let svg = svg("sequenceDiagram\nA->>B: I #9829; you; B-->>A: thanks");
    let words = words(&svg);
    assert!(words.contains(&"I ♥ you".to_string()), "{words:?}");
    assert!(words.contains(&"thanks".to_string()), "{words:?}");
}

#[test]
fn an_arrow_in_a_name_is_no_message() {
    let svg = svg("sequenceDiagram\nparticipant A as Input -> Output\nA->>B: send");
    let names = words(&svg);
    assert_eq!(
        names
            .iter()
            .filter(|word| *word == "Input -> Output")
            .count(),
        2
    );
    assert!(!names.contains(&"A".to_string()), "{names:?}");
}

#[test]
fn a_link_may_follow_a_class_without_a_space() {
    let svg = svg("flowchart LR\nA:::hot-->B\nclassDef hot fill:#f00");
    assert!(svg.contains("#f00"));
    assert_eq!(words(&svg), ["A", "B"]);
}

#[test]
fn links_from_a_node_to_itself_stand_apart() {
    let svg = svg("flowchart TD\nA -->|retry| A\nA -->|cancel| A");
    let tree = resvg::usvg::roxmltree::Document::parse(&svg).unwrap();
    let texts = tree.descendants().filter(|node| node.has_tag_name("text"));
    let xs: Vec<f32> = texts
        .filter_map(|node| node.attribute("x")?.parse().ok())
        .collect();
    assert!((xs[0] - xs[1]).abs() > 45.0, "{xs:?}");
}

#[test]
fn long_conditions_and_titles_are_inside_the_drawing() {
    let long = "W".repeat(30);
    for text in [
        format!("sequenceDiagram\nalt ok\nA->>B: yes\nelse {long}\nB->>A: no\nend"),
        format!("sequenceDiagram\nbox Aqua {long}\nparticipant A\nend"),
    ] {
        let (drawing, words) = right_edges(&text);
        assert!(words <= drawing, "{words} > {drawing} in {text}");
    }
}

#[test]
fn words_are_kept_as_they_are_written() {
    let wait = words(&svg("flowchart LR\nA -- Wait... --> B"));
    assert!(wait.contains(&"Wait...".to_string()), "{wait:?}");
    let branch = words(&svg("flowchart TD\nA[\"Use <branch> here\"]"));
    assert_eq!(branch.len(), 1, "no line break: {branch:?}");
    let services = words(&svg(
        "sequenceDiagram\nbox Lavender Services\nparticipant A\nend",
    ));
    assert!(services.contains(&"Services".to_string()), "{services:?}");
    let wrapped = words(&svg("sequenceDiagram\nA->>B:wrap: hello"));
    assert!(wrapped.contains(&"hello".to_string()), "{wrapped:?}");
}

/// Thirty nodes joined to forty by `link`: as many links as are drawn.
fn all_to_all(link: &str) -> String {
    let side = |name: &str, count: usize| {
        let names: Vec<String> = (0..count).map(|n| format!("{name}{n}")).collect();
        names.join(" & ")
    };
    format!("graph TD\n{} {link} {}\n", side("A", 30), side("B", 40))
}

#[test]
fn a_short_text_never_makes_a_huge_picture() {
    let spaces = " ".repeat(40_000);
    let many_lines = all_to_all(&format!("-->|{}x|", "\\n".repeat(80)));
    let texts = [
        format!("{many_lines}linkStyle default color:rgb(0,{spaces}0,0)"),
        format!(
            "sequenceDiagram\ncreate participant B as {}Z\n{}",
            "\\n".repeat(15_000),
            "destroy B\nA->>B:x\n".repeat(990)
        ),
        format!(
            "{}classDef c stroke:rgb(0,{spaces}0,0)\nclass {} c",
            all_to_all("e@-->"),
            vec!["e"; 1000].join(",")
        ),
    ];
    for text in texts {
        let start = std::time::Instant::now();
        if let Ok(drawing) = draw(&text, &COLORS) {
            assert!(drawing.svg.len() < 8_000_000, "{}", drawing.svg.len());
        }
        assert!(start.elapsed().as_secs() < 5, "{:?}", start.elapsed());
    }
}

#[test]
fn a_participant_comes_in_once() {
    let svg = svg(
        "sequenceDiagram\nA->>C: hi\ncreate participant B\nA->>B: one\ndestroy B\nA->>B: two\nA->>B: three",
    );
    let heads = words(&svg).iter().filter(|word| *word == "B").count();
    assert_eq!(heads, 1);
}

#[test]
fn a_link_from_a_wide_node_to_itself_is_seen() {
    let svg = svg(&format!("flowchart TD\nA[{}] --> A", "W".repeat(20)));
    let tree = resvg::usvg::roxmltree::Document::parse(&svg).unwrap();
    let text = tree.descendants().find(|n| n.has_tag_name("text")).unwrap();
    let middle: f32 = text.attribute("x").unwrap().parse().unwrap();
    let right = middle + label::text_width(&"W".repeat(20), false) / 2.0;
    let lines = tree.descendants().filter(|n| n.has_tag_name("path"));
    let reach = lines
        .filter_map(|line| line.attribute("d"))
        .filter(|d| d.matches('L').count() > 5)
        .flat_map(|d| d[1..].split('L').map(|p| p.split(' ').next().unwrap()))
        .map(|x| x.parse::<f32>().unwrap())
        .fold(0.0, f32::max);
    assert!(reach > right + 30.0, "{reach} is not past {right}");
}

#[test]
fn a_wide_text_on_a_link_from_a_node_to_itself_is_inside_the_drawing() {
    let text = format!("flowchart LR\nA -->|{}| A", "W".repeat(20));
    let (drawing, words) = right_edges(&text);
    assert!(words <= drawing, "{words} > {drawing}");
}

#[test]
fn the_message_that_brings_somebody_in_is_beside_them() {
    let wide = "W".repeat(20);
    let svg = svg(&format!(
        "sequenceDiagram\nparticipant A\ncreate participant B as {wide}\nA->>B: {wide}"
    ));
    let tree = resvg::usvg::roxmltree::Document::parse(&svg).unwrap();
    let texts = tree.descendants().filter(|n| n.has_tag_name("text"));
    let xs: Vec<f32> = texts
        .filter(|node| node.descendants().any(|n| n.text() == Some(&wide)))
        .map(|node| node.attribute("x").unwrap().parse().unwrap())
        .collect();
    let width = label::text_width(&wide, false);
    assert!((xs[0] - xs[1]).abs() > width, "{xs:?} are {width} wide");
}

#[test]
fn a_semicolon_after_an_ampersand_ends_a_message() {
    let words = words(&svg("sequenceDiagram\nA->>B: R&D; B-->>A: approved"));
    assert!(words.contains(&"R&D".to_string()), "{words:?}");
    assert!(words.contains(&"approved".to_string()), "{words:?}");
}

#[test]
fn quotes_keep_what_would_end_a_text() {
    let piped = words(&svg("flowchart LR\nA -->|\"read | write\"| B"));
    assert!(piped.contains(&"read | write".to_string()), "{piped:?}");
    let braces = "flowchart TD\nA@{ shape: rect, label: \"return {x}\" } --> B";
    let braces = words(&svg(braces));
    assert!(braces.contains(&"return {x}".to_string()), "{braces:?}");
    let title = "flowchart TD\nsubgraph one [\"a; b\"]\nA\nend";
    let title = words(&svg(title));
    assert!(title.contains(&"a; b".to_string()), "{title:?}");
}

#[test]
fn a_semicolon_ends_every_flowchart_statement() {
    for statement in [
        "style A fill:#999",
        "classDef hot fill:#999",
        "class A hot",
        "linkStyle 0 stroke:#999",
        "subgraph one; X; end",
    ] {
        let words = words(&svg(&format!("graph LR\nA --> B; {statement}; B --> Last")));
        assert!(
            words.contains(&"Last".to_string()),
            "{statement}: {words:?}"
        );
    }
}

#[test]
fn names_of_characters_and_dots_at_the_end_are_kept() {
    let hearts = "sequenceDiagram\nparticipant A as Alice #9829;\nNote over A: Thanks #9829;";
    let hearts = words(&svg(hearts));
    assert!(hearts.contains(&"Alice ♥".to_string()), "{hearts:?}");
    assert!(hearts.contains(&"Thanks ♥".to_string()), "{hearts:?}");
    for link in ["-. Wait... .->", "-. Wait... ..->"] {
        let wait = words(&svg(&format!("flowchart TD\nA {link} B")));
        assert!(wait.contains(&"Wait...".to_string()), "{link}: {wait:?}");
    }
}
