use ransack::{Condition, Predicate, Ransack, RansackError, Sort, SortDirection};
use serde_json::{json, Value};

fn records() -> Vec<Value> {
    vec![
        json!({
            "id": 1,
            "title": "Hello World",
            "body": "First post",
            "age": 30,
            "active": true,
            "price": 19.99,
            "deleted_at": null,
            "author": {"name": "Alice"},
            "tags": ["a", "b"]
        }),
        json!({
            "id": 2,
            "title": "Rust Guide",
            "body": "Learn rust",
            "age": 20,
            "active": false,
            "price": 5.0,
            "deleted_at": "2026-01-01",
            "author": {"name": "Bob"},
            "flag": "false"
        }),
        json!({
            "id": 3,
            "title": "hello again",
            "body": "   ",
            "age": 40,
            "active": true,
            "price": 120.5,
            "author": "not-an-object",
            "flag": "TRUE"
        }),
        json!({
            "id": 4,
            "title": "No Age",
            "age": null
        }),
    ]
}

fn ids_from(found: Vec<&Value>) -> Vec<i64> {
    found
        .iter()
        .map(|record| record["id"].as_i64().expect("record has a numeric id"))
        .collect()
}

fn run(query: &str) -> Vec<i64> {
    let data = records();
    let parsed = Ransack::parse(query).unwrap_or_else(|error| panic!("parse `{query}`: {error}"));
    ids_from(parsed.apply(&data))
}

#[test]
fn parse_and_apply_eq_and_not_eq() {
    assert_eq!(run("q[title_eq]=Hello+World"), vec![1]);
    assert_eq!(run("q[age_eq]=30"), vec![1]);
    assert_eq!(run("q[price_eq]=5"), vec![2]); // 5.0 equals "5"
    assert_eq!(run("q[id_eq]=2.0"), vec![2]);
    assert_eq!(run("q[active_eq]=true"), vec![1, 3]);
    assert_eq!(run("q[active_eq]=FALSE"), vec![2]);
    assert_eq!(run("q[title_eq]=hello+world"), Vec::<i64>::new());
    assert_eq!(run("q[age_eq]=abc"), Vec::<i64>::new());
    assert_eq!(run("q[age_eq]=null"), Vec::<i64>::new());
    assert_eq!(run("q[deleted_at_eq]=2026-01-01"), vec![2]);

    assert_eq!(run("q[age_not_eq]=30"), vec![2, 3]);
    assert_eq!(run("q[title_not_eq]=Rust+Guide"), vec![1, 3, 4]);
    assert_eq!(run("q[deleted_at_not_eq]=2026-01-02"), vec![2]);
    assert_eq!(run("q[deleted_at_not_eq]=2026-01-01"), Vec::<i64>::new());
}

#[test]
fn string_fields_are_not_coerced_to_numbers_and_booleans() {
    let data = vec![
        json!({"id": 1, "code": "042", "flag": "TRUE"}),
        json!({"id": 2, "code": "42", "flag": "true"}),
    ];

    let code_eq = Ransack::parse("q[code_eq]=42").unwrap().apply_owned(&data);
    assert_eq!(code_eq, vec![data[1].clone()]);

    let code_exact = Ransack::parse("q[code_eq]=042").unwrap().apply_owned(&data);
    assert_eq!(code_exact, vec![data[0].clone()]);

    // String fields compare exactly even for the Eq predicate.
    let flag_lower = Ransack::parse("q[flag_eq]=true")
        .unwrap()
        .apply_owned(&data);
    assert_eq!(flag_lower, vec![data[1].clone()]);
    let flag_upper = Ransack::parse("q[flag_eq]=TRUE")
        .unwrap()
        .apply_owned(&data);
    assert_eq!(flag_upper, vec![data[0].clone()]);
}

#[test]
fn cont_and_i_cont_variants() {
    assert_eq!(run("q[title_cont]=Hello"), vec![1]);
    assert_eq!(run("q[title_cont]=World"), vec![1]);
    assert_eq!(run("q[title_cont]=hello"), vec![3]);
    assert_eq!(run("q[title_not_cont]=Hello"), vec![2, 3, 4]);
    assert_eq!(run("q[body_cont]=post"), vec![1]);
    assert_eq!(run("q[body_not_cont]=post"), vec![2, 3]);
    assert_eq!(run("q[age_cont]=3"), Vec::<i64>::new());
    assert_eq!(run("q[age_not_cont]=3"), Vec::<i64>::new());
    assert_eq!(run("q[body_not_cont]=post&q[id_in]=3"), vec![3]);

    assert_eq!(run("q[title_i_cont]=HELLO"), vec![1, 3]);
    assert_eq!(run("q[title_i_cont]=RuSt"), vec![2]);
    assert_eq!(run("q[title_not_i_cont]=hello"), vec![2, 4]);
    assert_eq!(run("q[title_i_cont]=zzz"), Vec::<i64>::new());
    assert_eq!(run("q[author.name_i_cont]=ALI"), vec![1]);
    assert_eq!(run("q[body_not_i_cont]=HELLO"), vec![1, 2, 3]);
}

#[test]
fn i_cont_is_ascii_only() {
    let data = vec![
        json!({"id": 1, "text": "CAFÉ"}),
        json!({"id": 2, "text": "café"}),
    ];
    let found = Ransack::parse("q[text_i_cont]=CAFÉ").unwrap().apply(&data);
    assert_eq!(ids_from(found), vec![1]);
}

#[test]
fn start_and_end_variants() {
    assert_eq!(run("q[title_start]=Hello"), vec![1]);
    assert_eq!(run("q[title_start]=hello"), vec![3]);
    assert_eq!(run("q[title_not_start]=Hello"), vec![2, 3, 4]);
    assert_eq!(run("q[title_start]=World"), Vec::<i64>::new());
    assert_eq!(run("q[title_end]=World"), vec![1]);
    assert_eq!(run("q[title_end]=again"), vec![3]);
    assert_eq!(run("q[title_not_end]=World"), vec![2, 3, 4]);
    assert_eq!(run("q[body_end]=post"), vec![1]);
    assert_eq!(run("q[body_not_end]=post"), vec![2, 3]);
    assert_eq!(run("q[age_start]=3"), Vec::<i64>::new());
    assert_eq!(run("q[age_not_start]=3"), Vec::<i64>::new());
    assert_eq!(run("q[age_end]=0"), Vec::<i64>::new());
    assert_eq!(run("q[age_not_end]=0"), Vec::<i64>::new());
}

#[test]
fn comparison_predicates() {
    assert_eq!(run("q[age_gt]=20"), vec![1, 3]);
    assert_eq!(run("q[age_gt]=39"), vec![3]);
    assert_eq!(run("q[age_gt]=40"), Vec::<i64>::new());
    assert_eq!(run("q[age_gteq]=20"), vec![1, 2, 3]);
    assert_eq!(run("q[age_gteq]=30"), vec![1, 3]);
    assert_eq!(run("q[age_lt]=30"), vec![2]);
    assert_eq!(run("q[age_lt]=20"), Vec::<i64>::new());
    assert_eq!(run("q[age_lteq]=30"), vec![1, 2]);
    assert_eq!(run("q[age_lteq]=19"), Vec::<i64>::new());
    assert_eq!(run("q[price_gteq]=19.99"), vec![1, 3]);
    assert_eq!(run("q[price_lt]=19.99"), vec![2]);
    assert_eq!(run("q[age_gt]=abc"), Vec::<i64>::new());

    // Strings compare lexicographically.
    assert_eq!(run("q[title_gt]=Q"), vec![2, 3]);
    assert_eq!(run("q[title_lt]=I"), vec![1]);
    assert_eq!(run("q[title_gteq]=No+Age"), vec![2, 3, 4]);
    assert_eq!(run("q[title_lteq]=R"), vec![1, 4]);

    // Booleans compare false < true.
    assert_eq!(run("q[active_gt]=false"), vec![1, 3]);
    assert_eq!(run("q[active_gteq]=false"), vec![1, 2, 3]);
    assert_eq!(run("q[active_lteq]=false"), vec![2]);
    assert_eq!(run("q[active_gt]=true"), Vec::<i64>::new());

    // Arrays are not comparable; a string field compares as a string and an
    // object field is not comparable.
    assert_eq!(run("q[tags_gt]=a"), Vec::<i64>::new());
    assert_eq!(run("q[author_gt]=a"), vec![3]);
    assert_eq!(run("q[author_gt]=zzz"), Vec::<i64>::new());

    // Dotted path comparisons.
    assert_eq!(run("q[author.name_gt]=Alice"), vec![2]);
}
#[test]
fn in_and_not_in_predicates() {
    assert_eq!(run("q[id_in]=1,3"), vec![1, 3]);
    assert_eq!(run("q[id_in]=1,+3"), vec![1, 3]);
    assert_eq!(run("q[title_in]=Hello+World,Rust+Guide"), vec![1, 2]);
    assert_eq!(run("q[age_in]=20,40"), vec![2, 3]);
    assert_eq!(run("q[active_in]=true"), vec![1, 3]);
    assert_eq!(run("q[id_not_in]=1,2"), vec![3, 4]);
    assert_eq!(run("q[deleted_at_not_in]=x"), vec![2]);
    assert_eq!(run("q[age_not_in]=30"), vec![2, 3]);
    assert_eq!(run("q[id_in]="), Vec::<i64>::new());
    assert_eq!(run("q[id_not_in]="), vec![1, 2, 3, 4]);
    assert_eq!(run("q[id_in]=1,,3"), vec![1, 3]);
}

#[test]
fn array_params_and_repeated_values() {
    assert_eq!(run("q[id_in][]=1&q[id_in][]=3"), vec![1, 3]);
    assert_eq!(
        run("q%5Bid_in%5D%5B%5D=2&q%5Bid_in%5D%5B%5D=4&q%5Bs%5D=id+desc"),
        vec![4, 2]
    );
    assert_eq!(run("q[id_in]=1&q[id_in][]=3"), vec![1, 3]);
    assert_eq!(run("q[id_in][]=1&q[title_cont]=Rust"), Vec::<i64>::new());

    let parsed = Ransack::parse("q[id_in]=1&q[id_in][]=3").unwrap();
    assert_eq!(
        parsed.conditions(),
        &[Condition {
            fields: vec!["id".to_string()],
            predicate: Predicate::In,
            value: "1,3".to_string(),
        }]
    );

    let parsed = Ransack::parse("q[title_cont]=a&q[title_cont]=b").unwrap();
    assert_eq!(parsed.conditions().len(), 1);
    assert_eq!(parsed.conditions()[0].value, "a,b");
    assert_eq!(
        Ransack::parse("q[title_cont]=a&q[title_cont]=b")
            .unwrap()
            .apply(&records())
            .len(),
        0
    );
}

#[test]
fn null_not_null_present_blank() {
    assert_eq!(run("q[deleted_at_null]=1"), vec![1, 3, 4]);
    assert_eq!(run("q[deleted_at_not_null]=1"), vec![2]);
    assert_eq!(run("q[age_null]=1"), vec![4]);
    assert_eq!(run("q[body_null]=1"), vec![4]);
    assert_eq!(run("q[title_null]=1"), Vec::<i64>::new());

    assert_eq!(run("q[body_present]=1"), vec![1, 2]);
    assert_eq!(run("q[deleted_at_present]=1"), vec![2]);
    assert_eq!(run("q[active_present]=1"), vec![1, 2, 3]);
    assert_eq!(run("q[price_present]=1"), vec![1, 2, 3]);
    assert_eq!(run("q[tags_present]=1"), vec![1]);

    assert_eq!(run("q[body_blank]=1"), vec![3, 4]);
    assert_eq!(run("q[deleted_at_blank]=1"), vec![1, 3, 4]);
    assert_eq!(run("q[active_blank]=1"), vec![4]); // missing is blank
    assert_eq!(run("q[age_blank]=1"), vec![4]);

    // Value strings are ignored for these predicates.
    assert_eq!(run("q[deleted_at_null]=whatever"), vec![1, 3, 4]);
    assert_eq!(run("q[active_not_null]=whatever"), vec![1, 2, 3]);
}

#[test]
fn true_and_false_predicates() {
    assert_eq!(run("q[active_true]=ignored"), vec![1, 3]);
    assert_eq!(run("q[active_false]=ignored"), vec![2]);
    assert_eq!(run("q[flag_true]=ignored"), vec![3]);
    assert_eq!(run("q[flag_false]=ignored"), vec![2]);
    assert_eq!(run("q[title_true]=ignored"), Vec::<i64>::new());
    assert_eq!(run("q[title_false]=ignored"), Vec::<i64>::new());
}

#[test]
fn or_groups_match_any_field() {
    assert_eq!(run("q[title_or_body_cont]=Hello"), vec![1]);
    assert_eq!(run("q[title_or_body_cont]=Rust"), vec![2]);
    assert_eq!(run("q[title_or_body_cont]=rust"), vec![2]);
    assert_eq!(run("q[title_or_body_cont]=again"), vec![3]);
    assert_eq!(run("q[title_or_body_cont]=zzz"), Vec::<i64>::new());
    assert_eq!(run("q[title_or_body_start]=No"), vec![4]);
    assert_eq!(run("q[title_or_body_start]=First"), vec![1]);

    let parsed = Ransack::parse("q[title_or_body_cont]=x").unwrap();
    assert_eq!(
        parsed.conditions(),
        &[Condition {
            fields: vec!["title".to_string(), "body".to_string()],
            predicate: Predicate::Cont,
            value: "x".to_string(),
        }]
    );

    let data = records();
    let builder = Ransack::new().or_condition(&["title", "body", "flag"], Predicate::Eq, "TRUE");
    assert_eq!(ids_from(builder.apply(&data)), vec![3]);

    let builder = Ransack::new().or_condition(&["title", "body"], Predicate::Cont, "rust");
    assert_eq!(ids_from(builder.apply(&data)), vec![2]);
}

#[test]
fn conditions_are_combined_with_and() {
    assert_eq!(run("q[title_cont]=Hello&q[active_eq]=true"), vec![1]);
    assert_eq!(
        run("q[age_gteq]=20&q[age_lteq]=30&q[active_eq]=true"),
        vec![1]
    );
    assert_eq!(run("q[title_cont]=again&q[id_not_in]=1,2"), vec![3]);

    let data = records();
    let builder = Ransack::new()
        .condition("active", Predicate::True, "")
        .condition("age", Predicate::Gteq, "30");
    assert_eq!(ids_from(builder.apply(&data)), vec![1, 3]);
}

#[test]
fn dotted_paths_traverse_objects_or_are_missing() {
    assert_eq!(run("q[author.name_eq]=Alice"), vec![1]);
    assert_eq!(run("q[author.name_cont]=o"), vec![2]);
    assert_eq!(run("q[author.name_in]=Alice,Bob"), vec![1, 2]);
    assert_eq!(run("q[author.name_null]=1"), vec![3, 4]);
    assert_eq!(run("q[author.name_not_null]=1"), vec![1, 2]);
    assert_eq!(run("q[author_eq]=Alice"), Vec::<i64>::new());
    assert_eq!(run("q[author.name.first_cont]=a"), Vec::<i64>::new());
}

#[test]
fn sort_asc_desc_missing_and_stable() {
    // null/missing sorts first ascending and last descending.
    assert_eq!(run("q[s]=age+asc"), vec![4, 2, 1, 3]);
    assert_eq!(run("q[s]=age+desc"), vec![3, 1, 2, 4]);
    assert_eq!(run("q[s]=id+desc"), vec![4, 3, 2, 1]);
    assert_eq!(run("q[s]=id"), vec![1, 2, 3, 4]);
    assert_eq!(run("q[s]=title+asc"), vec![1, 4, 2, 3]);
    assert_eq!(run("q[s]=active+asc,id+desc"), vec![4, 2, 3, 1]);
    assert_eq!(run("q[s]=active+desc,id+desc"), vec![3, 1, 2, 4]);
    assert_eq!(run("q[s]=active+asc"), vec![4, 2, 1, 3]); // stable for ties
    assert_eq!(run("q[s]=author.name+asc"), vec![3, 4, 1, 2]);
    assert_eq!(run("q[s]=author.name+desc"), vec![2, 1, 3, 4]);
}

#[test]
fn sort_mixed_types_by_rank() {
    let data = vec![
        json!({"name": "str", "k": "b"}),
        json!({"name": "num", "k": 5}),
        json!({"name": "null", "k": null}),
        json!({"name": "bool", "k": true}),
        json!({"name": "arr", "k": [1]}),
        json!({"name": "missing"}),
    ];
    let names = |query: &str| -> Vec<String> {
        let parsed = Ransack::parse(query).unwrap();
        parsed
            .apply(&data)
            .iter()
            .map(|record| record["name"].as_str().unwrap().to_string())
            .collect()
    };
    assert_eq!(
        names("q[s]=k+asc"),
        vec!["null", "missing", "bool", "num", "str", "arr"]
    );
    assert_eq!(
        names("q[s]=k+desc"),
        vec!["arr", "str", "num", "bool", "null", "missing"]
    );

    let arrays = vec![
        json!({"id": 1, "k": [1, 2]}),
        json!({"id": 2, "k": [1]}),
        json!({"id": 3, "k": [0]}),
    ];
    let parsed = Ransack::parse("q[s]=k+asc").unwrap();
    assert_eq!(ids_from(parsed.apply(&arrays)), vec![3, 2, 1]);

    let objects = vec![
        json!({"id": 1, "k": {"b": 2}}),
        json!({"id": 2, "k": {"a": 1}}),
    ];
    let parsed = Ransack::parse("q[s]=k+asc").unwrap();
    assert_eq!(ids_from(parsed.apply(&objects)), vec![2, 1]);
}

#[test]
fn filter_runs_before_sort() {
    assert_eq!(run("q[active_eq]=true&q[s]=age+desc"), vec![3, 1]);
    assert_eq!(run("q[age_gteq]=20&q[s]=age+asc"), vec![2, 1, 3]);
}

#[test]
fn repeated_sorts_append() {
    assert_eq!(run("q[s]=active+desc&q[s]=id+desc"), vec![3, 1, 2, 4]);

    let parsed = Ransack::parse("q[s]=active+desc&q[s]=id+desc").unwrap();
    assert_eq!(
        parsed.sorts(),
        &[
            Sort {
                field: "active".to_string(),
                direction: SortDirection::Desc,
            },
            Sort {
                field: "id".to_string(),
                direction: SortDirection::Desc,
            },
        ]
    );
}

#[test]
fn parse_ignores_other_params_and_accepts_leading_question_mark() {
    assert_eq!(run("page=2&per=10&sort=name&q[active_eq]=true"), vec![1, 3]);
    assert_eq!(run("?q[title_cont]=Rust"), vec![2]);
    assert_eq!(run("q%5Btitle_cont%5D=Rust"), vec![2]);
    assert_eq!(run("q%5Btitle_cont%5D=Hello+World"), vec![1]);
    assert_eq!(run("q%5Btitle_cont%5D=Hello%20World"), vec![1]);

    let parsed = Ransack::parse("q[created_at_not_eq]=x").unwrap();
    assert_eq!(parsed.conditions()[0].fields, vec!["created_at"]);
    assert_eq!(parsed.conditions()[0].predicate, Predicate::NotEq);
    assert_eq!(parsed.conditions()[0].value, "x");

    let parsed = Ransack::parse("q[not_eq_cont]=x").unwrap();
    assert_eq!(parsed.conditions()[0].fields, vec!["not_eq"]);
    assert_eq!(parsed.conditions()[0].predicate, Predicate::Cont);
}

#[test]
fn longest_predicate_suffix_wins() {
    let cases = [
        ("not_i_cont", Predicate::NotICont),
        ("not_start", Predicate::NotStart),
        ("not_cont", Predicate::NotCont),
        ("not_null", Predicate::NotNull),
        ("present", Predicate::Present),
        ("not_end", Predicate::NotEnd),
        ("i_cont", Predicate::ICont),
        ("not_eq", Predicate::NotEq),
        ("not_in", Predicate::NotIn),
        ("false", Predicate::False),
        ("blank", Predicate::Blank),
        ("start", Predicate::Start),
        ("gteq", Predicate::Gteq),
        ("lteq", Predicate::Lteq),
        ("null", Predicate::Null),
        ("true", Predicate::True),
        ("cont", Predicate::Cont),
        ("end", Predicate::End),
        ("eq", Predicate::Eq),
        ("gt", Predicate::Gt),
        ("lt", Predicate::Lt),
        ("in", Predicate::In),
    ];
    for (suffix, predicate) in cases {
        let query = format!("q[score_{suffix}]=value");
        let parsed = Ransack::parse(&query).unwrap_or_else(|error| panic!("{query}: {error}"));
        assert_eq!(parsed.conditions().len(), 1, "{query}");
        assert_eq!(parsed.conditions()[0].fields, vec!["score"], "{query}");
        assert_eq!(parsed.conditions()[0].predicate, predicate, "{query}");
    }
}

#[test]
fn parse_errors() {
    assert_eq!(
        Ransack::parse("q[title_bogus]=x"),
        Err(RansackError::UnknownPredicate("bogus".to_string()))
    );
    assert_eq!(
        Ransack::parse("q[title_or_body_bogus]=x"),
        Err(RansackError::UnknownPredicate("bogus".to_string()))
    );
    assert!(matches!(
        Ransack::parse("q[title_]=x"),
        Err(RansackError::UnknownPredicate(suffix)) if suffix.is_empty()
    ));

    for query in [
        "q[_cont]=x",
        "q[_bogus]=x",
        "q[title]=x",
        "q[]=x",
        "q[title_cont=x",
        "q[title_cont][extra]=x",
        "q[id_in][]=1&q[id_in][bad]=2",
        "q[_or_title_cont]=x",
        "q[a_or__or_b_cont]=x",
        "q[s]=",
        "q[s]=name+sideways",
        "q[s]=name+asc+extra",
        "q[s]=,name",
    ] {
        assert!(
            matches!(Ransack::parse(query), Err(RansackError::InvalidQuery(_))),
            "expected InvalidQuery for `{query}`, got {:?}",
            Ransack::parse(query)
        );
    }
}

#[test]
fn builder_api_and_defaults() {
    let data = records();
    let empty = Ransack::new();
    assert_eq!(empty, Ransack::default());
    assert!(empty.conditions().is_empty());
    assert!(empty.sorts().is_empty());
    assert_eq!(ids_from(empty.apply(&data)), vec![1, 2, 3, 4]);
    assert_eq!(empty.apply_owned(&data), data);

    let query = Ransack::new()
        .condition("active", Predicate::True, "")
        .condition("age", Predicate::Gteq, "30")
        .sort("age", SortDirection::Desc);
    assert_eq!(
        query.conditions(),
        &[
            Condition {
                fields: vec!["active".to_string()],
                predicate: Predicate::True,
                value: String::new(),
            },
            Condition {
                fields: vec!["age".to_string()],
                predicate: Predicate::Gteq,
                value: "30".to_string(),
            },
        ]
    );
    assert_eq!(
        query.sorts(),
        &[Sort {
            field: "age".to_string(),
            direction: SortDirection::Desc,
        }]
    );
    assert_eq!(ids_from(query.apply(&data)), vec![3, 1]);

    let owned = query.apply_owned(&data);
    assert_eq!(owned, vec![data[2].clone(), data[0].clone()]);
}

#[test]
fn non_object_records_are_treated_as_missing_fields() {
    let data = vec![json!({"id": 1}), json!("text"), json!(null), json!([1, 2])];

    let null_id = Ransack::parse("q[id_null]=1").unwrap();
    assert_eq!(null_id.apply(&data).len(), 3);
    assert_eq!(null_id.apply(&data)[0], &json!("text"));

    let not_null_id = Ransack::parse("q[id_not_null]=1").unwrap();
    assert_eq!(not_null_id.apply(&data), vec![&data[0]]);

    let sorted = Ransack::parse("q[s]=id+asc").unwrap();
    let values: Vec<&Value> = sorted.apply(&data);
    assert_eq!(values[0], &json!("text"));
    assert_eq!(values[1], &json!(null));
    assert_eq!(values[2], &json!([1, 2]));
    assert_eq!(values[3], &json!({"id": 1}));
}

#[test]
fn sort_with_unknown_field_keeps_stable_order() {
    assert_eq!(run("q[s]=missing_field+asc"), vec![1, 2, 3, 4]);
    assert_eq!(run("q[s]=missing_field+desc"), vec![1, 2, 3, 4]);
}

#[test]
fn i_cont_matches_ascii_case_without_unicode_folding() {
    let data = vec![
        json!({"id": 1, "name": "ÄBC"}),
        json!({"id": 2, "name": "aBcDe"}),
        json!({"id": 3, "name": ""}),
        json!({"id": 4, "name": null}),
    ];
    let ids = |query: Ransack| ids_from(query.apply(&data));

    assert_eq!(
        ids(Ransack::new().condition("name", Predicate::ICont, "bc")),
        vec![1, 2]
    );
    assert_eq!(
        ids(Ransack::new().condition("name", Predicate::ICont, "Äbc")),
        vec![1]
    );
    assert_eq!(
        ids(Ransack::new().condition("name", Predicate::ICont, "äbc")),
        Vec::<i64>::new()
    );
    assert_eq!(
        ids(Ransack::new().condition("name", Predicate::ICont, "BCDE")),
        vec![2]
    );
    assert_eq!(
        ids(Ransack::new().condition("name", Predicate::ICont, "")),
        vec![1, 2, 3]
    );
    assert_eq!(
        ids(Ransack::new().condition("name", Predicate::NotICont, "bc")),
        vec![3]
    );
}

#[test]
fn apply_owned_matches_sorted_references_without_changing_input() {
    let data = records();
    let query = Ransack::parse("q[active_eq]=true&q[s]=age+desc").unwrap();
    let expected = ids_from(query.apply(&data));
    let owned = query.apply_owned(&data);
    assert_eq!(expected, vec![3, 1]);
    assert_eq!(
        owned
            .iter()
            .map(|record| record["id"].as_i64().unwrap())
            .collect::<Vec<_>>(),
        expected
    );
    assert_eq!(data, records());
}

#[test]
fn unicode_fields_and_values_match_without_panics() {
    let data = vec![
        json!({"id": 1, "café": "café"}),
        json!({"id": 2, "café": "other"}),
    ];
    let found = Ransack::parse("q[caf%C3%A9_i_cont]=CAF%C3%A9")
        .unwrap()
        .apply(&data);
    assert_eq!(ids_from(found), vec![1]);
    let found = Ransack::parse("q[caf%C3%A9_i_cont]=CAF%C3%89")
        .unwrap()
        .apply(&data);
    assert_eq!(ids_from(found), Vec::<i64>::new());
}

#[test]
fn i_cont_short_and_long_needles_do_not_panic() {
    let data = vec![
        json!({"id": 1, "text": "é"}),
        json!({"id": 2, "text": "abcé"}),
    ];
    let long = Ransack::parse("q[text_i_cont]=éé").unwrap().apply(&data);
    assert_eq!(ids_from(long), Vec::<i64>::new());
    let empty = Ransack::parse("q[text_i_cont]=").unwrap().apply(&data);
    assert_eq!(ids_from(empty), vec![1, 2]);
    let folded = Ransack::parse("q[text_i_cont]=ABC%C3%A9")
        .unwrap()
        .apply(&data);
    assert_eq!(ids_from(folded), vec![2]);
}

#[test]
fn builder_empty_fields_and_or_lists_match_nothing_without_panicking() {
    let data = records();
    assert_eq!(
        ids_from(
            Ransack::new()
                .or_condition(&[], Predicate::Eq, "x")
                .apply(&data)
        ),
        Vec::<i64>::new()
    );
    assert_eq!(
        ids_from(
            Ransack::new()
                .condition("", Predicate::Eq, "x")
                .apply(&data)
        ),
        Vec::<i64>::new()
    );
    let sorted = Ransack::new().sort("", SortDirection::Desc).apply(&data);
    assert_eq!(ids_from(sorted), vec![1, 2, 3, 4]);
}

#[test]
fn numeric_boundaries_compare_exactly() {
    let data = vec![
        json!({"id": 1, "n": u64::MAX}),
        json!({"id": 2, "n": i64::MIN}),
        json!({"id": 3, "n": 2.5}),
    ];
    for (query, expected) in [
        ("q[n_eq]=18446744073709551615", vec![1]),
        ("q[n_eq]=-9223372036854775808", vec![2]),
        ("q[n_gteq]=18446744073709551615", vec![1]),
        ("q[n_lt]=-9223372036854775807", vec![2]),
        ("q[n_gt]=2", vec![1, 3]),
        ("q[n_eq]=2.5", vec![3]),
    ] {
        let found = Ransack::parse(query).unwrap().apply(&data);
        assert_eq!(ids_from(found), expected, "{query}");
    }
}
