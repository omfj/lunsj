//! HTML views.

use maud::{DOCTYPE, Markup, html};

use crate::route::Lunch;

const STYLE: &str = include_str!("./assets/style.css");

pub fn home(lunches: &[Lunch]) -> Markup {
    html! {
        (DOCTYPE)
        html lang="no" {
            head {
                meta charset="utf-8";
                meta name="viewport" content="width=device-width, initial-scale=1";
                title { "Lunsj" }
                style { (STYLE) }
            }
            body {
                main {
                    h1 { "Lunsj" }
                    form method="post" action="/lunch" {
                        input type="text" name="name" placeholder="Navn på rett" required;
                        (rating_input("ole_magnus", "Ole Magnus"))
                        (rating_input("mathias", "Mathias"))
                        (rating_input("sander", "Sander"))
                        button type="submit" { "Legg til" }
                    }
                    table {
                        thead {
                            tr {
                                th { "Navn" }
                                th.num { "Ole Magnus" }
                                th.num { "Mathias" }
                                th.num { "Sander" }
                                th.num { "Snitt" }
                                th { "Dato" }
                                th {}
                            }
                        }
                        tbody {
                            @if lunches.is_empty() {
                                tr { td.empty colspan="7" { "Ingen lunsjer registrert ennå." } }
                            }
                            @for lunch in lunches {
                                tr {
                                    td title=(lunch.name) { (lunch.name) }
                                    td.num { (rating(lunch.ole_magnus)) }
                                    td.num { (rating(lunch.mathias)) }
                                    td.num { (rating(lunch.sander)) }
                                    td.num {
                                        strong {
                                            @if let Some(average) = lunch.average() {
                                                (format!("{average:.1}"))
                                            } @else {
                                                "–"
                                            }
                                        }
                                    }
                                    td { (lunch.date) }
                                    td {
                                        form method="post" action=(format!("/lunch/{}/delete", lunch.id))
                                            onsubmit="return confirm('Slette lunsjen?')" {
                                            button.delete type="submit" title="Slett" { "×" }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

fn rating_input(name: &str, label: &str) -> Markup {
    html! {
        input type="number" name=(name) placeholder=(label) title=(label)
            min="1" max="100";
    }
}

fn rating(value: Option<i64>) -> Markup {
    html! {
        @if let Some(value) = value {
            (value)
        } @else {
            "–"
        }
    }
}
