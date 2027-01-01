use super::*;

/// Draws at the start of 1970.
fn draw(text: &str, colors: &Colors) -> Result<Drawing, Error> {
    super::draw(text, colors, 0)
}

pub const COLORS: Colors = {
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
        series: [light; 8],
    }
};

const FLOWCHART: &str = "---\ntitle: Ship it\n---\nflowchart LR\n\
    a([Start]) -- go --> b{OK?} & c[(Store)]\nsubgraph one [Group]\ndirection TB\n\
    d@{ shape: doc, label: \"`**x**`\" } -.-> e((e))\nend\nb ==>|yes| one\nb --> b\n\
    classDef hot fill:#f96,stroke:#333\nclass d hot";
const SEQUENCE: &str = "sequenceDiagram\nautonumber\nactor A as Ann\ncreate participant B\n\
    A->>+B: hi<br/>there\nalt good\nB-->>-A: ok\nelse bad\nNote over A,B: #9829;\nend\n\
    rect rgb(1, 2, 3)\nA-)A: self\nend\ndestroy B\nA-xB: bye";

const CLASS: &str = "classDiagram\ndirection LR\nnamespace A.B[\"The b\"] {\nclass Duck~T~:::hot {\n\
    <<interface>>\n+List~int~ eggs$\n#swim(int far)* bool\n}\n}\nAnimal <|-- Duck : is a\n\
    Animal \"1\" *--o \"0..*\" Egg\nbar ()-- Duck\nnote for Duck \"can<br>fly\"\nclassDef hot fill:#f96\n\
    Duck --> Duck : self";
const STATE: &str = "stateDiagram-v2\n[*] --> s1\nstate \"Long one\" as s1\ns1 --> Both : go %% why\n\
    state Both {\na --> b\n--\n[*] --> c\nc --> [*]\n}\nstate pick <<choice>>\nBoth --> pick\n\
    state f <<fork>>\npick --> f: n > 0\nf --> [*]\nnote right of s1\nlook\nhere\nend note\n\
    Both --> Both\nBoth --> a\nclass s1 hot\nclassDef hot font-style:italic";
const ENTITY: &str = "erDiagram\nsubgraph shop [The shop]\nCUSTOMER[Client] ||--o{ ORDER : places\nend\n\
    ORDER {\nstring id PK, FK \"the key\"\nlist~int~ items\n}\n\"Line item\":::hot many(1) optionally to 1 ORDER : in\n\
    shop ||--|| ORDER : has\nORDER ||--o| ORDER : copies\nclassDef hot fill:#f96";
const GANTT: &str = "gantt\ntitle Plan\ndateFormat YYYY-MM-DD\naxisFormat %d %b\nexcludes weekends\n\
    tickInterval 1week\nsection One\nBuild : crit, active, b, 2024-01-04, 5d\nShip : milestone, s, after b, 0d\n\
    section Two\nTest : done, until s\nFreeze : vert, 2024-01-08, 1d\ntodayMarker stroke:#0f0";
const GIT: &str = "gitGraph TB:\ncommit id: \"first\" tag: \"v1\"\nbranch dev order: 2\ncommit type: REVERSE\n\
    commit id:\"x\" type:HIGHLIGHT\ncheckout main\nmerge dev tag: \"v2\"\ncherry-pick id:\"x\"";
const MINDMAP: &str = "mindmap\n  root((Middle))\n    a[One]\n      b))Bang((\n    ::icon(fa fa-book)\n\
    \x20   c[\"`two **lines**\nhere`\"]\n    d{{Six}}\n    Plain";
const PIE: &str = "pie showData\ntitle Pets\n\"Dogs\" : 386\n\"Cats\" : 85.5\n\"None\" : 0";

#[test]
fn a_drawing_is_well_formed_and_has_its_words() {
    for (text, words) in [
        (FLOWCHART, &["Ship it", "Start", "Group", "yes"][..]),
        (SEQUENCE, &["Ann", "there", "[good]", "self", "bye"]),
        (
            CLASS,
            &[
                "A",
                "The b",
                "«interface»",
                "+List<int> eggs",
                "0..*",
                "fly",
                "bar",
            ],
        ),
        (STATE, &["Long one", "go", "Both", "n > 0", "here", "c"]),
        (
            ENTITY,
            &["The shop", "Client", "PK, FK", "the key", "list<int>"],
        ),
        (
            GANTT,
            &["Plan", "Build", "Ship", "Test", "Freeze", "07 Jan"],
        ),
        (GIT, &["main", "dev", "first", "v2", "cherry-pick: x"]),
        (MINDMAP, &["Middle", "Bang", "lines", "Six", "Plain"]),
        (PIE, &["Pets", "Dogs [386]", "82%"]),
        (
            REQUIREMENT,
            &[
                "«Requirement»",
                "need",
                "must",
                "High",
                "a/b",
                "«satisfies»",
            ],
        ),
        (
            C4,
            &[
                "Bank",
                "«person»",
                "Customer",
                "[SQL]",
                "[container]",
                "Mail, all",
                "[HTTPS]",
            ],
        ),
        (
            USE_CASE,
            &[
                "Ann",
                "«Staff»",
                "The shop",
                "Buy it",
                "a.b[1]",
                "Look here",
                "«include»",
            ],
        ),
        (SWIMLANES, &["Team one", "Ok?", "Empty", "yes"]),
        (BLOCK, &["Wide one", "Yes", "B", "The group", "Six", "why"]),
        (
            ARCHITECTURE,
            &[
                "Cloud",
                "Public API",
                "Deep",
                "lambda",
                "My data",
                "ec2",
                "reads",
            ],
        ),
        (
            VENN,
            &["Overlap", "Alpha", "React", "Beta", "Both", "Shared", "All"],
        ),
        (
            CYNEFIN,
            &[
                "Response",
                "Look into it",
                "Confusion",
                "+1 more",
                "Learned",
                "Again",
            ],
        ),
        (
            ISHIKAWA,
            &[
                "Blurry photo",
                "Process",
                "Out of focus",
                "LENS",
                "Dirty lens",
            ],
        ),
        (
            RAILROAD,
            &["Numbers", "digit", "+", "any other", "but not", "list"],
        ),
        (
            WARDLEY,
            &[
                "Tea",
                "Public",
                "Cup of Tea",
                "heats",
                "Gas",
                "Look",
                "Here",
                "Push",
                "Odd",
            ],
        ),
        (
            EVENTS,
            &[
                "Cart",
                "AddItem",
                "description: string",
                "Shop",
                "price: 20.4",
                "Events",
            ],
        ),
        (
            ZENUML,
            &[
                "Calls", "Ann", "Bob", "why", "Hello", "ask(1)", "«2»", "[ok]", "no",
            ],
        ),
        (AGENTS, &["Team", "Ask", "Look up", "Guide", "The API"]),
        (
            JSON,
            &[
                "Manifest", "$", "checkout", "ports", "[2]", "ports[1]", "null", "{2}",
            ],
        ),
        (
            YAML,
            &[
                "deploy",
                "push",
                "main",
                "steps[0]",
                "depth",
                "make make test",
            ],
        ),
        (
            INSIDE,
            &["Checkout", "Cart", "Calls", "Ann", "Hello", "Done"],
        ),
        (GRID, &["A", "first", "B", "Group", "C", "D", "over"]),
        (GRID_MAP, &["Services", "Api", "Worker", "Free"]),
        (
            TIMELINE,
            &["Long ago", "It began", "Later", "Three at 10:30"],
        ),
        (JOURNEY, &["My day", "Work", "Make tea", "Cat"]),
        (QUADRANT, &["Reach", "High", "Bad ", "Grow", "A"]),
        (
            XY_CHART,
            &["Sales", "feb, mar", "In $", "Bars", "Peak", "40", "12"],
        ),
        (RADAR, &["Grades", "Math", "s", "Alice", "b"]),
        (PACKET, &["TCP", "Source Port", "URG", "Rest of it", "31"]),
        (KANBAN, &["Todo", "Write, soon", "X-7", "me", "Done & gone"]),
        (TREEMAP, &["Budget", "Pay", "700,000", "701,200.5"]),
        (TREE_VIEW, &["src/", "a.rs", "the start", "b c"]),
        (SANKEY, &["Homes, all", "56.25", "The \"end\"", "Grid"]),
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
    for text in ["", "notadiagram\na", "nonsense"] {
        assert_eq!(draw(text, &COLORS), Err(Error::Unsupported), "{text}");
    }
}

#[test]
fn nothing_typed_halfway_breaks_it() {
    // as it is while somebody types, and with any one char missing
    for text in [
        FLOWCHART,
        SEQUENCE,
        CLASS,
        STATE,
        ENTITY,
        GANTT,
        GIT,
        MINDMAP,
        PIE,
        REQUIREMENT,
        C4,
        USE_CASE,
        SWIMLANES,
        BLOCK,
        ARCHITECTURE,
        VENN,
        CYNEFIN,
        ISHIKAWA,
        RAILROAD,
        WARDLEY,
        EVENTS,
        ZENUML,
        AGENTS,
        JSON,
        YAML,
        INSIDE,
        GRID,
        GRID_MAP,
        TIMELINE,
        JOURNEY,
        QUADRANT,
        XY_CHART,
        RADAR,
        PACKET,
        KANBAN,
        TREEMAP,
        TREE_VIEW,
        SANKEY,
    ] {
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

const REQUIREMENT: &str = "requirementDiagram\ndirection LR\nrequirement need:::hot {\nid: 1.1\n\
    text: \"*must* be **good**\"\nrisk: High\nverifymethod: test\n}\nelement \"the thing\" {\n\
    type: word doc\ndocref: a/b\n}\n\"the thing\" - satisfies -> need\nneed <- contains - \"the thing\"\n\
    classDef hot fill:#f96";
const C4: &str = "C4Container\ntitle Bank\nPerson(p, \"Customer\", \"Has <br/> an account\")\n\
    Container_Boundary(b, \"Online\") {\nContainerDb(db, \"Store\", \"SQL\", \"Keeps it\")\n\
    SystemQueue_Ext(q, \"Mail, all\")\n}\nBiRel(p, db, \"Uses\", \"HTTPS\")\nRel_U(q, db, \"Tells\")\n\
    UpdateElementStyle(p, $bgColor=\"red\")\nUpdateRelStyle(p, db, $lineColor=\"blue\")";
const USE_CASE: &str = "usecase\ndirection LR\nactor Ann(\"`**Ann**`\")@{ type: hollow, business: true } <<Staff>>\n\
    systemBoundary shop[\"The shop\"]@{ type: package }:::hot\nactor Bob\nBuy(\"Buy it\")@{ business: true }\n\
    Pay[Pay now]\nend\njson Data@{ \"a\": { \"b\": [1, \"x\"] } }\nnote for Buy \"Look here\"\n\
    Ann go@-- \"does, often\" ---> Buy\nBob --|> Ann\nBuy ..> : include Pay\nPay --> Data\n\
    classDef hot stroke:#f96\nstyle go stroke:#06c";
const SWIMLANES: &str = "swimlane LR\nsubgraph one [Team one]\na[Ask] --> b{Ok?}\nend\n\
    subgraph Two\nc[Do it]\nend\nsubgraph Empty\nend\nb -->|yes| c\nb -->|no| a\nc --> Empty";
const BLOCK: &str = "block\ncolumns 3\na[\"Wide one\"]:2 go<[\"Yes\"]>(right, down)\nspace b((\"B\"))\n\
    block:in[\"The group\"]:3\ncolumns 1\nc{{Six}}\nend\na -- \"why\" --> b\nin --> a\nb <--> b\n\
    style a fill:#f96\nclassDef hot stroke:#333\nclass in hot";
const ARCHITECTURE: &str = "architecture\ntitle Cloud\ngroup api(cloud)[Public API]\n\
    group deep(logos:aws-lambda)[Deep] in api\nservice db(database)[My data] in deep\n\
    service web(aws:ec2)[Web] in api\nservice out(internet)[Out]\njunction j in api\n\
    db{group}:R -[reads]-> L:web\nweb:T <-- B:out\nj:L -- R:web\nj:T -- R:out\ndb:R -- R:j\n\
    align row web j";
const VENN: &str = "venn\ntitle \"Overlap\"\nset A[\"Alpha\"]:20\ntext A1[\"React\"]\nset Beta\n\
    set C\nunion A,Beta[\"Both\"]:3\ntext AB[\"Shared\"]\nunion A,Beta,C[\"All\"]\n\
    style A fill:#ff6b6b\nstyle A,Beta color:#333\nstyle A1 color:red";
const CYNEFIN: &str = "cynefin\ntitle Response\ncomplex\n\"Look into it\"\nconfusion\n\"a\"\n\"b\"\n\"c\"\n\"d\"\n\
    complex --> clear : \"Learned\"\nclear --> chaotic\nchaotic --> confusion\nclear --> complicated : \"Again\"";
const ISHIKAWA: &str = "ishikawa\n  Blurry photo\n  Process\n    Out of focus\n  Equipment\n    LENS\n\
    \x20     Dirty lens\n    Old";
const RAILROAD: &str = "railroad-ebnf\ntitle \"Numbers\"\nnumber = [ \"+\" | \"-\" ] digit { digit } ;\n\
    digit = \"0\" | \"1\" | ? any other ? - 'x' ;\nlist = (number \",\")* number+ ;";
const WARDLEY: &str = "wardley\ntitle Tea\nanchor Public [0.95, 0.63]\ncomponent Cup of Tea [0.79, 0.61] (buy) (inertia)\n\
    component Kettle [0.43, 0.35] label [-60, 10]\nPublic -> Cup of Tea\nCup of Tea +'heats'> Kettle\n\
    evolve Kettle 0.62\npipeline Kettle {\ncomponent \"Gas\" [0.3]\n}\nnote \"Look\" [0.3, 0.4]\n\
    annotations [0.1, 0.9]\nannotation 1,[0.4, 0.4] \"Here\"\naccelerator \"Push\" [0.2, 0.2]\n\
    evolution New / Odd -> Common@1";
const EVENTS: &str = "eventmodeling\ntf 01 ui Cart\ntf 02 cmd AddItem { description: string }\n\
    tf 03 evt Shop.Added [[Added01]]\nrf 04 evt Outside.Moved\ntf 05 rmo Items ->> 03 ->> 04\n\
    data Added01 {\n  price: 20.4\n}";
const ZENUML: &str = "zenuml\ntitle Calls\n@Actor Ann\nB as Bob\n// **why**\nAnn->B: Hello\nr = B.ask(1) {\n\
    new C(2)\nif(ok) {\nC.go()\n} else {\nreturn no\n}\n}";
const AGENTS: &str = "agentflow LR\nflow team[\"Team\"]\nask[\"Ask\"]@{ shape: input, value: \"x\" }\n\
    ask --> tool[\"Look up\"]@{ shape: tool }\nend\nglobal\ndoc[\"Guide\"]@{ shape: refdoc }\nend\n\
    connector api[\"The API\"]\ntool -.- doc";
const JSON: &str = "---\ntitle: Manifest\n---\njson\ndirection LR\nclassDef hot fill:#fef3c7\n\
    deep.er@{ view: collapsed }\n{\"name\": \"checkout\", \"ports\": [80, {\"to\": null}], \"deep\": {\"er\": {\"x\": 1, \"y\": 2}}}\n\
    class ports[1],deep hot";
const YAML: &str = "yaml\ndirection LR\n\nname: deploy\non:\n  push: [main, dev]\nsteps:\n  - uses: checkout\n\
    \x20   with: {depth: 0}\n  - run: |\n      make\n      make test";
const INSIDE: &str = "stateDiagram\n[*] --> out\nmermaid out[\"Checkout\"] {\nflowchart LR\nCart --> in\n\
    mermaid in[\"Calls\"] {\nsequenceDiagram\nAnn->>Bob: Hello\n}\n}\nout --> [*] : Done";
const GRID: &str = "---\nconfig:\n  layout: grid\n  grid:\n    rowGap: 40\n    placements:\n      A: { row: 1, column: 1 }\n\
    \x20     G: { row: 2, column: 2 }\n---\nflowchart\nA -->|first| B@{ row: 1, column: 3, verticalAlign: top }\n\
    subgraph G[\"Group\"]\nC --> D\nend\nA --> D\nB --> A\nD --> D\nA -- over --> G";
const GRID_MAP: &str = "---\nconfig:\n  layout: grid\n  grid:\n    placements:\n      s:\n        - { row: 2, column: 1 }\n\
    \x20       - { row: 1, column: 2 }\n---\nmindmap\n  root((Services))\n    s[Api]\n    s[Worker]\n    Free";
const TIMELINE: &str = "timeline TD\ntitle Long ago\n2000 : It began<br>here\nsection Later\n\
    2004 : One : Two\n : Three at 10:30";
const JOURNEY: &str = "journey\ntitle My day\nsection Work\nMake tea: 5: Me\nDo it: 1: Me, Cat\n\
    section Home\nSit: 3";
const QUADRANT: &str = "quadrantChart\ntitle Reach\nx-axis Low --> High\ny-axis \"Bad ❤\"\n\
    quadrant-1 Grow\nquadrant-3 Stop\nA: [0.3, 0.6]\nB:::hot: [0, 1] radius: 9, color: red\n\
    classDef hot stroke-width: 3px, stroke-color: #0f0";
const XY_CHART: &str = "---\nconfig:\n  xyChart:\n    showDataLabel: true\n---\n\
    xychart horizontal\ntitle \"Sales\"\nx-axis Month [jan, \"feb, mar\"]\n\
    y-axis \"In $\" -10 --> 50\nbar \"Bars\" [12, -3]\nline [20 \"Peak\", 7.5]";
const RADAR: &str = "radar\ntitle Grades\naxis m[\"Math\"], s, e[\"English\"]\n\
    curve a[\"Alice\"]{1, 2, 3}, b{ m: 3, e: 1, s: 2 }\nmax 4\nmin 0\nticks 3\ngraticule polygon";
const PACKET: &str = "packet\ntitle TCP\n0-15: \"Source Port\"\n16: \"URG\"\n+30: \"Rest of it\"";
const KANBAN: &str = "kanban\n  Todo\n    [Write, soon]\n    a[Ship]@{ ticket: X-7, assigned: 'me', \
    priority: 'High' }\n  done[Done & gone]";
const TREEMAP: &str = "treemap\n\"Budget\"\n    \"Pay\": 700000\n    \"Rest\":::hot\n        \
    \"Tea\": 1200.5\n        \"Nothing\": 0\nclassDef hot fill:#f96,stroke:#333;";
const TREE_VIEW: &str = "treeView\n├── src/\n│   ├── a.rs :::highlight icon(x:y) ## the start\n\
    │   └── \"b c\"\n└── README.md";
const SANKEY: &str = "sankey\n\nGrid,\"Homes, all\",113.7\nGrid,Lost,56.25\nWind,Grid,170\n\
    Lost,\"The \"\"end\"\"\",3";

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

#[test]
fn a_state_that_holds_others_can_lead_to_itself() {
    let heads = |text: &str| svg(text).matches(r#"stroke-width="1.5""#).count();
    let inner = "stateDiagram\nstate X {\na --> b\n}";
    assert_eq!(
        heads(&format!("{inner}\nX --> X : again")),
        heads(inner) + 1
    );
}

#[test]
fn a_gantt_axis_writes_no_date_twice() {
    let drawn = svg("gantt\naxisFormat %Y-%m-%d\na : 2024-01-01, 20h");
    assert_eq!(drawn.matches("2024-01-01").count(), 1);
    // and a long one has more than one
    let drawn = svg("gantt\ndateFormat YYYY\naxisFormat %Y\na : 0001, 9999");
    assert!(
        drawn.contains(">2000<") && drawn.contains(">8000<"),
        "{drawn}"
    );
}

#[test]
fn no_text_takes_long_to_read() {
    let many = |text: &str, times: usize| text.repeat(times);
    let numbered =
        |count: usize, line: fn(usize) -> String| (0..count).map(line).collect::<String>();
    let slow = [
        format!(
            "flowchart TD\nA\nclass {}A {}x",
            many("A,", 3000),
            many("x,", 3000)
        ),
        format!("classDiagram\nclass A {{\n+{}\n}}", many("~a", 24_000)),
        format!("stateDiagram-v2\n{}", many("A:x\n", 12_000)),
        format!("stateDiagram-v2\n{}", many("A;", 24_000)),
        format!("classDiagram\n{}", many("A;", 24_000)),
        format!("erDiagram\n{}", many("A;", 24_000)),
        format!(
            "%%{{init: {{{}{}}}%%\nflowchart TD\nA",
            many("{", 24_000),
            many("x:1,", 6000)
        ),
        format!("%%{{init:\n{}", many("x\n", 24_000)),
        format!(
            "gantt\ndateFormat {}\nexcludes {}\nA:1d",
            many("[]", 12_000),
            many("x ", 12_000)
        ),
        format!("gantt\n{}", many("a:1d\n", 9000)),
        format!("gantt\nA:{}1d", many("done,", 9000)),
        format!(
            "requirementDiagram\nelement a {{\n{}}}",
            many("id:1\n", 9000)
        ),
        format!(
            "requirementDiagram\n{}",
            numbered(1190, |n| format!("a{}-copies->b{}\n", n % 290, n % 283))
        ),
        format!(
            "C4Context\n{}",
            many("Rel(a,b,c)\n", 1190) + &many("UpdateRelStyle(a,b,red)\n", 1400)
        ),
        format!(
            "C4Context\n{}",
            numbered(590, |n| format!(
                "Person(a{n},b,c)\nRel(a{},a{n},d)\n",
                n / 2
            ))
        ),
        format!(
            "usecase\n{}",
            numbered(1190, |n| format!("a{} --> b{}\n", n % 290, n % 283))
        ),
        format!("usecase\na {}b", many("-- a ", 9000)),
        format!("usecase\njson a@{{\"a\":[{}1]}}", many("1,", 20_000)),
        format!(
            "swimlane\n{}",
            numbered(300, |n| format!(
                "subgraph a{n}\nb{n}-->b{}\nend\n",
                n * 7 % 300
            ))
        ),
        format!("block\n{}", many("a-->b\n", 1190)),
        format!(
            "block\ncolumns 7\n{}",
            numbered(590, |n| format!("a{n}:{}\n", n % 9 + 1))
        ),
        format!("block\n{}{}", many("block\n", 38), many("end\n", 38)),
        format!(
            "architecture\n{}",
            numbered(590, |n| format!("service a{n}\n"))
                + &numbered(589, |n| format!("a{n}:R--L:a{}\n", n / 2 + 1))
        ),
        format!(
            "architecture\n{}",
            numbered(38, |n| format!("group a{n} in a{}\n", n + 1)) + "group a38"
        ),
        format!(
            "architecture\nservice a\nservice b\nalign row {}",
            many("a b ", 9000)
        ),
        format!(
            "venn\n{}",
            numbered(24, |n| format!("set a{n}\n"))
                + &numbered(95, |n| format!("union a{},a{}\n", n % 24, (n * 7 + 1) % 24))
        ),
        format!("ishikawa\na\n{}", many(" b\n  c\n   d\n", 166)),
        format!("railroad-ebnf\na = {} ;", many("b* | ", 2900) + "c"),
        format!("railroad-ebnf\na = {}b{} ;", many("(", 39), many(")*", 39)),
        format!(
            "wardley\n{}",
            numbered(590, |n| format!("component a{n} [0.{n}, 0.5]\n"))
                + &numbered(1100, |n| format!("a{}->a{}\n", n % 590, n % 7))
        ),
        format!(
            "eventmodeling\n{}",
            numbered(590, |n| format!(
                "tf {n} {} a{n}.b\n",
                ["ui", "cmd", "evt"][n % 3]
            ))
        ),
        format!("zenuml\n{}{}", many("A.a() {\n", 38), many("}", 38)),
        format!("zenuml\n{}", many("x = A.b(c)\n", 1990)),
        format!("json\n[{}1]", many("[1,{\"a\":1}],", 190)),
        format!("yaml\n{}", many("- a: [1, 2]\n", 290)),
        format!("yaml\n{}", many("a\n", 20_000)),
        format!("yaml\na: [{}", many("\n'", 20_000)),
        format!(
            "graph\n{}",
            numbered(60, |n| format!(
                "mermaid m{n} {{\ngraph\n{}}}\n",
                "a --> b --> c --> a\n".repeat(10)
            ))
        ),
        format!(
            "graph\n{}{}",
            numbered(4, |n| format!("mermaid m{n} {{\ngraph\n")),
            numbered(290, |n| format!("a{n} --> a{}\n", n / 2)) + &many("}\n", 4)
        ),
        format!(
            "---\nconfig:\n  layout: grid\n---\ngraph\n{}",
            numbered(590, |n| format!("a{n} --> a{}\n", n * 7 % 590))
        ),
        format!(
            "---\nconfig:\n  layout: grid\n---\ngraph\n{}{}",
            numbered(39, |n| format!("subgraph g{n}\na{n}\n")),
            many("end\n", 39) + &numbered(200, |n| format!("a{} --> a{}\n", n % 39, n * 7 % 39))
        ),
        format!(
            "---\nconfig:\n  layout: grid\n---\ngraph\n{}",
            numbered(300, |n| format!("a{n}@{{ row: 1 }} --> a{}\n", n * 7 % 300))
        ),
        format!(
            "---\nconfig:\n  layout: grid\n---\ngraph\n{}",
            many("a -->|x| b\n", 1190)
        ),
        format!("timeline\n{}", many("a : b\n", 8000)),
        format!("timeline\na{}", many(": b", 16_000)),
        format!("journey\n{}", numbered(6000, |n| format!("a:1:{n}\n"))),
        format!("quadrantChart\n{}", many("a:[0,0]\n", 6000)),
        format!(
            "xychart\nbar [1{}]\nline [1{}]",
            many(",1", 12_000),
            many(",1", 12_000)
        ),
        format!("xychart\n{}", many("bar [1]\n", 6000)),
        format!("radar\naxis {}", numbered(8000, |n| format!("a{n},")) + "z"),
        format!("radar\naxis a\n{}", many("curve c{1}\n", 4500)),
        format!("packet\n{}", many("+1:a\n", 9000)),
        format!("kanban\n{}", many("a\n b\n", 9000)),
        format!("treemap\n{}", many("a:1\n", 12_000)),
        format!(
            "treemap\n{}",
            numbered(300, |n| format!("{}a\n", " ".repeat(n)))
        ),
        format!("treeView\n{}", many("a\n b\n", 9000)),
        format!(
            "sankey\n{}",
            numbered(1200, |n| format!("{},{},1\n", n % 500, n % 500 + 1))
        ),
        format!(
            "sankey\n{}",
            numbered(1200, |n| format!("{},{},1\n", n % 30, 30 + n % 41))
        ),
    ];
    let mut late = Vec::new();
    for text in &slow {
        let time = || {
            let start = std::time::Instant::now();
            // whether it is drawn or too large does not matter here
            let _ = draw(text, &COLORS);
            start.elapsed()
        };
        // what else the computer does can make one time long, but not every one
        let took = (0..3).map(|_| time()).find(|took| took.as_millis() <= 600);
        if took.is_none() {
            let took = time();
            late.push(format!(
                "{took:?}: {}",
                text.chars().take(40).collect::<String>()
            ));
        }
    }
    assert!(late.is_empty(), "{late:#?}");
}

#[test]
fn a_name_that_starts_like_a_description_is_a_name() {
    let drawn = svg("classDiagram\naccTitleManager --> Account\naccTitle: not shown");
    assert!(drawn.contains("accTitleManager") && !drawn.contains("not shown"));
    let drawn = svg("erDiagram\naccDescription {\nstring name\n}\naccDescr {\nnot shown\n}\nB");
    assert!(drawn.contains("accDescription") && !drawn.contains("not shown"));
}

#[test]
fn an_underscore_in_a_name_is_shown() {
    let drawn = svg("erDiagram\nUSER_ACCOUNT ||--o{ _id : owns\n\"an *old* one_two\"");
    for name in ["USER_ACCOUNT", "_id", "one_two"] {
        assert!(drawn.contains(name), "{name} in {drawn}");
    }
}

#[test]
fn compact_namespaces_are_side_by_side_under_their_full_names() {
    let text = "---\nconfig:\n  class:\n    hierarchicalNamespaces: false\n---\nclassDiagram\n\
                namespace Company {\nclass CEO\nnamespace Engineering {\nclass Developer\n}\n}";
    assert!(svg(text).contains("Company.Engineering"));
}

#[test]
fn a_long_count_at_the_end_of_a_line_is_inside_the_drawing() {
    let width = |text: &str| draw(text, &COLORS).unwrap().width;
    let plain = width("classDiagram\nA --> B");
    assert!(width("classDiagram\nA \"1000000000\" --> B") > plain + 40.0);
}

#[test]
fn a_comment_after_the_line_between_parts_leaves_them_apart() {
    let parts = |line: &str| {
        svg(&format!(
            "stateDiagram-v2\nstate X {{\n[*] --> A\n{line}\n[*] --> B\n}}"
        ))
    };
    assert_eq!(parts("-- %% another"), parts("--"));
}

#[test]
fn a_note_ends_only_on_a_line_that_says_so() {
    let drawn =
        svg("stateDiagram-v2\nnote right of A\nPlease send notes tomorrow.\nend note\nA --> B");
    assert!(drawn.contains("tomorrow."), "{drawn}");
}

#[test]
fn a_colour_is_the_same_in_capitals() {
    let text = |fill: &str| svg(&format!("flowchart TD\nA[Important]\nstyle A fill:{fill}"));
    assert_eq!(text("Black").replace("Black", "black"), text("black"));
}

#[test]
fn large_slices_are_kept_and_shared() {
    let drawn = svg("pie showData\n\"A\" : 16777217\n\"B\" : 16777216");
    assert!(drawn.contains("[16777217]"), "{drawn}");
    let huge = "9".repeat(308);
    let drawn = svg(&format!("pie\n\"A\" : {huge}\n\"B\" : {huge}"));
    assert_eq!(drawn.matches("50%").count(), 2);
}

#[test]
fn shares_stand_as_near_the_middle_as_the_text_asks() {
    let text = |at: &str| {
        svg(&format!(
            "---\nconfig:\n  pie:\n    textPosition: {at}\n---\npie\n\"A\" : 1\n\"B\" : 1"
        ))
    };
    assert_ne!(text("0.25"), text("0.5"));
}

#[test]
fn milestones_of_one_moment_have_rows_of_their_own() {
    let height = |mode: &str| {
        let text = format!(
            "---\ndisplayMode: {mode}\n---\ngantt\nA : milestone, 2024-01-01, 0d\n\
             B : milestone, 2024-01-01, 0d"
        );
        draw(&text, &COLORS).unwrap().height
    };
    assert_eq!(height("compact"), height("wide"));
}

#[test]
fn tags_side_by_side_do_not_meet() {
    let tag = "W".repeat(20);
    let text = format!("gitGraph\ncommit id:\"A\" tag:\"{tag}\"\ncommit id:\"B\" tag:\"{tag}\"");
    let wide = label::text_width(&tag, false);
    assert!(draw(&text, &COLORS).unwrap().width > 2.0 * wide);
}

#[test]
fn the_names_under_a_sequence_diagram_can_be_left_out() {
    let text = |is_on: bool| {
        format!(
            "---\nconfig:\n  sequence:\n    mirrorActors: {is_on}\n---\nsequenceDiagram\nAnn->>Bob: Hi"
        )
    };
    let count = |svg: &str| words(svg).iter().filter(|word| *word == "Ann").count();
    assert_eq!(count(&svg(&text(true))), 2);
    assert_eq!(count(&svg(&text(false))), 1);
}

#[test]
fn json_characters_outside_the_first_plane_are_read() {
    for text in [
        r#"json {"status":"\uD83D\uDE80 \u0041"}"#,
        "usecase\njson P@{ \"status\": \"\\uD83D\\uDE80 \\u0041\" }",
    ] {
        // the two are in different fonts
        let drawn = svg(text);
        assert!(drawn.contains("🚀") && drawn.contains(" A<"), "{text}");
    }
    // half of one stands for nothing, and takes nothing with it
    let drawn = svg(r#"json {"a":"\uD83D\u0041x"}"#);
    assert!(drawn.contains("\u{fffd}") && drawn.contains("Ax"));
}

#[test]
fn documents_can_be_named_as_beta() {
    for kind in ["json", "json-beta"] {
        let config = "---\nconfig:\n  json:\n    collapseDepth: 0\n---\n";
        let drawn = words(&svg(&format!("{config}{kind}\n{{\"a\": {{\"b\": 1}}}}")));
        assert!(drawn.contains(&"{1}".to_string()) && !drawn.contains(&"b".to_string()));
    }
    assert!(svg("yaml-beta\na: 1").contains('1'));
}

#[test]
fn a_style_that_is_no_number_is_left_out() {
    let drawn = svg(
        "flowchart\nA\nstyle A stroke-width:NaN,opacity:Infinity,stroke-dasharray:5 inf\nB\n\
         style B stroke-width:3px,opacity:0.5,stroke-dasharray:5 2",
    );
    assert!(!drawn.contains("NaN") && !drawn.contains("inf") && !drawn.contains("Infinity"));
    for kept in [
        r#"stroke-width="3""#,
        r#"opacity="0.5""#,
        r#"stroke-dasharray="5 2""#,
    ] {
        assert!(drawn.contains(kept), "{kept}");
    }
    let drawn = svg("quadrantChart\nA: [0.5, 0.5] radius: NaN, stroke-width: NaN");
    assert!(!drawn.contains("NaN"));
}

#[test]
fn a_mistake_in_the_settings_of_a_grid_is_on_its_line() {
    let line = |text: &str| match draw(text, &COLORS) {
        Err(Error::Invalid { line, .. }) => line,
        other => panic!("{other:?}"),
    };
    let config = |placements: &str| {
        format!(
            "---\nconfig:\n  layout: grid\n  grid:\n    placements:\n{placements}\n---\nflowchart\nA"
        )
    };
    assert_eq!(line(&config("      A:\n        row: 1.5")), 7);
    assert_eq!(line(&config("      A: { row: x }")), 6);
    assert_eq!(
        line(&config(
            "      A:\n        - { row: 1 }\n\n        - { row: x }"
        )),
        9
    );
    let directive =
        "\n%%{init: {\"layout\": \"grid\",\n\"grid\": {\"verticalAlign\": \"up\"}}}%%\ngraph\nA";
    assert_eq!(line(directive), 3);
    let inner = config("      A:\n        row: 1.5");
    assert_eq!(line(&format!("graph\nmermaid m {{\n{inner}\n}}")), 9);
}

#[test]
fn a_grid_has_far_rows() {
    svg(
        "---\nconfig:\n  layout: grid\n---\nflowchart\nA@{ row: 1000000000, column: -9007199254740991 }",
    );
}

#[test]
fn a_drawing_that_would_be_endless_is_too_large() {
    let blocks = |deep: usize| {
        let (open, close) = ("columns 200\nblock\n".repeat(deep), "end\n".repeat(deep));
        format!("block\n{open}x\n{close}")
    };
    let inner = |name: &str| format!("mermaid {name} {{\n{}}}\n", blocks(4));
    let grid = format!(
        "---\nconfig:\n  layout: grid\n---\nswimlane\n{}{}{}A@{{ row: 1, column: 1 }}\n\
         B@{{ row: 1, column: 3 }}\nC@{{ row: 2, column: 2 }}\nA --> B",
        inner("A"),
        inner("B"),
        inner("C")
    );
    for text in [blocks(18), grid] {
        assert!(matches!(draw(&text, &COLORS), Err(Error::TooLarge)));
    }
}

#[test]
fn what_is_small_as_a_text_takes_little_memory() {
    let many = |text: &str, times: usize| text.repeat(times);
    let frames: String = (100..700)
        .map(|n| format!("tf {n} evt E [[D]]\n"))
        .collect();
    let keys: Vec<String> = (0..3300).map(|n| format!("k{n}:1")).collect();
    let members: String = (0..8000).map(|n| format!("P{n}\n")).collect();
    let texts = [
        format!("yaml\n{}x", many("&a ", 16_000)),
        format!(
            "yaml\n- &a {}\n- &b\n{}- &c\n{}- &d\n{}{}",
            many("x", 47_000),
            many("  - *a\n", 10),
            many("  - *b\n", 10),
            many("  - *c\n", 10),
            many("- *d\n", 14)
        ),
        format!(
            "eventmodeling\ndata D {{\n{}}}\n{frames}",
            many("x\n", 18_000)
        ),
        format!(
            "json\n{{\"{}\":[{}0]}}",
            many("k", 25_000),
            many("0,", 11_999)
        ),
        format!(
            "flowchart TD\nA\nclass {}A {}",
            many("A,", 11_999),
            many("x", 25_000)
        ),
        format!(
            "%%{{init: {{{}:{{{}}}}}}}%%\ntimeline\na : b",
            many("p", 24_000),
            keys.join(",")
        ),
        format!("packet\n+32000: \"{}\"", many("_", 49_000)),
        format!("flowchart TD\nA & B -->|{}| C & D", many("_", 49_000)),
        format!(
            "---\nconfig:\n  layout: grid\n  grid:\n    columns: 1\n---\nmindmap\nR\n{}",
            many(" x\n", 16_000)
        ),
        format!("zenuml\ngroup G {{\n{members}}}"),
    ];
    for text in texts {
        let name: String = text.chars().take(40).collect();
        let start = std::time::Instant::now();
        let _ = draw(&text, &COLORS);
        let took = start.elapsed();
        assert!(took.as_secs() < 4, "{took:?}: {name}");
    }
}

#[test]
fn an_answer_goes_to_who_called() {
    let drawn = words(&svg(
        "zenuml\nClient->Service.request() {\n  return result\n}",
    ));
    assert!(drawn.contains(&"result".to_string()));
    let source = Source::read("zenuml\nClient->Service.request() {\n  return result\n}");
    let diagram = format!("{:?}", sequence::zenuml::read(&source).unwrap());
    assert!(!diagram.contains("starter"), "{diagram}");
}

#[test]
fn a_brace_in_a_text_does_not_end_the_data_of_a_frame() {
    let drawn =
        svg("eventmodeling\ntf 01 evt A `json`{ \"value\": \"}\" }\ntf 02 evt B { size: 5\" }");
    assert!(drawn.contains("size"), "{drawn}");
}

#[test]
fn close_parts_of_a_wardley_map_are_joined() {
    let text = "wardley\ncomponent A [0.5, 0.50]\ncomponent B [0.5, 0.52]\nA +'data'> B";
    assert!(words(&svg(text)).contains(&"data".to_string()));
}

#[test]
fn a_mistake_in_a_radar_curve_is_on_its_line() {
    let text = "radar\naxis A, B, C\ncurve sample{\n  10,\n  broken,\n  30\n}";
    let error = draw(text, &COLORS).unwrap_err();
    assert!(matches!(error, Error::Invalid { line: 5, .. }), "{error:?}");
}

/// Where a text stands, and its colour.
fn spot(svg: &str, word: &str) -> (f32, f32, String) {
    let tree = resvg::usvg::roxmltree::Document::parse(svg).unwrap();
    let mut texts = tree.descendants().filter(|node| node.has_tag_name("text"));
    let is_word = |node: &resvg::usvg::roxmltree::Node| {
        let parts = node.descendants().filter(|part| part.is_text());
        parts.filter_map(|part| part.text()).collect::<String>() == word
    };
    let node = texts.find(is_word).unwrap_or_else(|| panic!("no {word}"));
    let number = |name| node.attribute(name).unwrap().parse().unwrap();
    let color = node.attribute("fill").unwrap().to_string();
    (number("x"), number("y"), color)
}

#[test]
fn an_axis_of_numbers_is_as_long_as_the_chart_with_one_value_too() {
    let drawn = svg("xychart\nx-axis 0 --> 100\ny-axis 0 --> 10\nline [5]");
    assert!(spot(&drawn, "100").0 - spot(&drawn, "20").0 > 100.0);
}

#[test]
fn the_value_of_a_bar_below_0_is_on_its_own_side() {
    let chart = |outside: bool| {
        svg(&format!(
            "---\nconfig:\n  xyChart:\n    showDataLabel: true\n    showDataLabelOutsideBar: {outside}\n\
             ---\nxychart\nx-axis [Loss, Gain]\ny-axis -10 --> 10\nbar [-8, 8]"
        ))
    };
    let (inside, outside) = (chart(false), chart(true));
    assert!(spot(&inside, "-8").1 < spot(&outside, "-8").1);
    assert!(spot(&inside, "8").1 > spot(&outside, "8").1);
}

#[test]
fn texts_of_points_are_for_lines_and_beside_them_when_they_go_down() {
    let chart = |way: &str| {
        svg(&format!(
            "---\nconfig:\n  themeVariables:\n    xyChart:\n      plotColorPalette: 'red, blue'\n---\n\
             xychart {way}\nx-axis [A, B]\ny-axis 0 --> 10\nbar [3 \"Ignored\", 5]\nline [4 \"First\", 4 \"Other\"]"
        ))
    };
    let (down, across) = (chart("horizontal"), chart(""));
    assert!(!words(&down).contains(&"Ignored".to_string()));
    // `A` is beside the first point, or under it
    assert!((spot(&down, "First").1 - spot(&down, "A").1).abs() < 2.0);
    assert!((spot(&across, "First").0 - spot(&across, "A").0).abs() < 2.0);
    assert_eq!(spot(&down, "First").2, "blue");
}

#[test]
fn wide_nodes_of_a_sankey_diagram_are_apart() {
    let width = |nodes: usize| {
        let text = format!("---\nconfig:\n  sankey:\n    nodeWidth: {nodes}\n---\nsankey\nA,B,10");
        draw(&text, &COLORS).unwrap().width
    };
    assert_eq!(width(200) - width(10), 2.0 * 190.0);
}

#[test]
fn a_directive_goes_over_a_list_before_it() {
    let text = "---\ngantt:\n  axisFormat:\n    - x\n---\n\
                %%{init: {\"gantt\": {\"axisFormat\": \"%Y\"}}}%%\ngantt\na : 2024-01-01, 1d";
    assert!(words(&svg(text)).contains(&"2024".to_string()));
    let text = "---\ngantt:\n  axisFormat: '%d'\n---\n\
                %%{init: {\"gantt\": {\"axisFormat\": \"%Y\"}}}%%\ngantt\na : 2024-01-01, 1d";
    assert!(words(&svg(text)).contains(&"2024".to_string()));
}

#[test]
fn a_class_given_again_is_the_last_one() {
    let red = svg(
        "flowchart TD\nA\nclassDef red fill:#ff0000\nclassDef blue fill:#0000ff\n\
                   class A red\nclass A blue\nclass A red",
    );
    assert!(red.contains("#ff0000") && !red.contains("#0000ff"), "{red}");
}

#[test]
fn lengths_of_every_unit_svg_has_are_kept() {
    for width in ["2mm", "0.1cm", "1pc", "1ex", "0.1in", "3"] {
        let drawn = svg(&format!("flowchart LR\nA\nstyle A stroke-width:{width}"));
        assert!(
            drawn.contains(&format!("stroke-width=\"{width}\"")),
            "{width}"
        );
    }
}

/// Where the text `word` stands: the numbers of its `x` and `y`.
fn place_of(drawn: &str, word: &str) -> (f32, f32) {
    let end = drawn.find(&format!(">{word}<")).expect("it is drawn");
    let tag = &drawn[..end];
    let number = |name: &str| {
        let at = tag.rfind(&format!(" {name}=\"")).unwrap() + name.len() + 3;
        tag[at..].split('"').next().unwrap().parse().unwrap()
    };
    (number("x"), number("y"))
}

#[test]
fn values_below_bars_are_not_on_the_names_of_categories() {
    let config = "---\nconfig:\n  xyChart:\n    showDataLabel: true\n    \
                  showDataLabelOutsideBar: true\n---\n";
    let text = "x-axis [Loss, Gain]\ny-axis -10 --> 10\nbar [-10, 10]";
    let upright = svg(&format!("{config}xychart\n{text}"));
    // the axis has a -10 too, and is drawn first
    let value = upright.rfind(">-10<").unwrap();
    let (_, value) = place_of(&upright[value - 200..], "-10");
    let (_, name) = place_of(&upright, "Loss");
    assert!(name - value > 14.0, "{value} {name}");
}

#[test]
fn a_short_links_text_is_on_the_map() {
    let drawn = svg(
        "wardley\ncomponent A [1, 0.50] label [0, 20]\ncomponent B [1, 0.52] label [0, 20]\n\
         A +'data'> B",
    );
    let top: f32 = {
        let view = drawn.split("viewBox=\"").nth(1).unwrap();
        view.split(' ').nth(1).unwrap().parse().unwrap()
    };
    assert!(
        place_of(&drawn, "data").1 - 10.0 > top,
        "{top} {:?}",
        place_of(&drawn, "data")
    );
}

#[test]
fn a_grid_of_large_diagrams_is_refused_before_links_are_laid() {
    let inner = "block\ncolumns 200\nblock\ncolumns 200\nspace\nend\n";
    let text = format!(
        "---\nconfig:\n  layout: grid\n  grid:\n    columns: 2\n---\nflowchart TD\n\
         mermaid A {{\n{inner}}}\nmermaid B {{\n{inner}}}\nA --> B"
    );
    assert!(matches!(draw(&text, &COLORS), Err(Error::TooLarge)));
}

#[test]
fn an_inch_mark_ends_no_frame_later() {
    let drawn = svg("eventmodeling\ntf 01 evt A { size: 5\" }; tf 02 evt B { size: 6\" }");
    let words = words(&drawn);
    assert!(words.contains(&"B".to_string()), "{words:?}");
}

#[test]
fn a_date_format_in_the_settings_is_no_longer_than_in_the_text() {
    let text = format!(
        "---\nconfig:\n  gantt:\n    axisFormat: '{}'\n---\ngantt\na : 2024-01-01, 10d",
        "%c".repeat(200)
    );
    let error = draw(&text, &COLORS).unwrap_err();
    assert!(matches!(error, Error::Invalid { line: 4, .. }), "{error:?}");
}

#[test]
fn shapes_that_open_alike_end_at_their_own_edge() {
    for (text, expected) in [
        (
            "A[/Christmas\\] --> B[/Shopping/]",
            ["Christmas", "Shopping"],
        ),
        ("A[\\Up/] --> B[\\Down\\]", ["Up", "Down"]),
        ("A[/One/] --> B[/Two\\]", ["One", "Two"]),
    ] {
        let words = words(&svg(&format!("flowchart TD\n{text}")));
        assert_eq!(words, expected, "{text}");
    }
}

#[test]
fn a_subgraph_can_lead_to_itself() {
    let text = "flowchart TD\nsubgraph G\nA --> B\nend\nG -->|retry| G";
    assert!(words(&svg(text)).contains(&"retry".to_string()));
    // but what is in one that is folded is not shown
    let text = "flowchart TD\nsubgraph G\nA -->|inner| A\nend\nG@{ view: collapsed }";
    assert!(!words(&svg(text)).contains(&"inner".to_string()));
}

#[test]
fn messages_are_numbered_in_parts_too() {
    let drawn = svg(
        "sequenceDiagram\nautonumber 10 0.25\nA->>B: First\nB->>A: Second\nA->>B: Third\nA->>B: x\nA->>B: y",
    );
    let words = words(&drawn);
    for number in ["10", "10.25", "10.5", "10.75", "11"] {
        assert!(words.contains(&number.to_string()), "{number}: {words:?}");
    }
}

#[test]
fn a_character_by_name_ends_no_message() {
    let message = |name: &str| {
        let text = format!("sequenceDiagram\nA->>B: Is #{name}; rising");
        words(&svg(&text))
    };
    assert!(message("alpha").contains(&"Is α rising".to_string()));
    assert!(message("Omega").contains(&"Is Ω rising".to_string()));
    // one that yked does not know stays as it is written
    let unknown = message("gjcy");
    assert!(
        unknown.contains(&"Is #gjcy; rising".to_string()),
        "{unknown:?}"
    );
}

#[test]
fn keys_with_quotes_are_told_from_paths() {
    let text = "json\n[\"a b\"][\"c d\"]@{ view: collapsed }\n\
                {\"a b\": {\"c d\": {\"first\": 1}}, \"a b\\\"][\\\"c d\": {\"second\": 2}}";
    let shown = words(&svg(text));
    assert!(shown.contains(&"second".to_string()), "{shown:?}");
    assert!(!shown.contains(&"first".to_string()), "{shown:?}");
    let text = "json\n[\"a\\\"b\"]@{ view: collapsed }\n{\"a\\\"b\": {\"first\": 1}}";
    assert!(!words(&svg(text)).contains(&"first".to_string()));
}

#[test]
fn a_key_that_starts_as_a_statement_is_in_the_document() {
    for key in ["style guide", "class list"] {
        let words = words(&svg(&format!("yaml\n{key}: draft\nowner: Alice")));
        assert!(words.contains(&key.to_string()), "{key}: {words:?}");
    }
}

#[test]
fn what_has_a_name_is_used_again_in_brackets() {
    let words_of = |text: &str| words(&svg(text));
    let used = words_of("yaml\nd: &d\n  retries: 3\nservices: [*d, {x: *d}]");
    let count = used.iter().filter(|word| *word == "retries").count();
    assert_eq!(count, 3, "{used:?}");
    let used = words_of("yaml\na: [&one first, *one]");
    assert_eq!(used.iter().filter(|word| *word == "first").count(), 2);
    let missing = draw("yaml\na: [*gone]", &COLORS);
    assert!(matches!(missing, Err(Error::Invalid { line: 2, .. })));
    // not more of it than fits
    let many = format!(
        "yaml\na: &a [{}1]\nb: [{}1]",
        "1,".repeat(5000),
        "*a,".repeat(9000)
    );
    assert!(matches!(draw(&many, &COLORS), Err(Error::TooLarge)));
}

#[test]
fn names_of_a_sankey_diagram_that_face_each_other_are_apart() {
    let drawn = svg("sankey\nWWWWWWWWWW,MMMMMMMMMM,10");
    let (left, right) = (
        place_of(&drawn, "WWWWWWWWWW").0,
        place_of(&drawn, "MMMMMMMMMM").0,
    );
    let width = label::Label::plain("WWWWWWWWWW").size.width;
    assert!(left + width < right, "{left} + {width}, {right}");
}

#[test]
fn everyone_in_a_task_is_shown_on_it() {
    let drawn = svg("journey\nsection Review\nApprove: 4: A,B,C,D,E,F,G,H,I,J,K,L,M,N,O,P");
    // a mark is a circle as wide as 12, which is a path moved to its place
    let marks = drawn
        .split("<path ")
        .filter(|path| path.contains("d=\"M-6 0A6 6"));
    let places: Vec<f32> = marks
        .map(|path| {
            let place = path.split("translate(").nth(1).unwrap();
            place.split(' ').next().unwrap().parse().unwrap()
        })
        .filter(|&x: &f32| x >= 0.0)
        .collect();
    assert!(places.len() >= 16, "{places:?}");
    assert!(places.iter().all(|&x| x < 150.0), "{places:?}");
}
