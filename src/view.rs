//! HTML views.

use maud::{DOCTYPE, Markup, html};

use crate::route::{Lunch, Place};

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
                        select name="place" title="Sted" {
                            option value="" { "Sted" }
                            @for place in Place::ALL {
                                option value=(place.as_str()) { (place.as_str()) }
                            }
                        }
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
                                th { "Sted" }
                                th { "Dato" }
                                th {}
                            }
                        }
                        tbody {
                            @if lunches.is_empty() {
                                tr { td.empty colspan="8" { "Ingen lunsjer registrert ennå." } }
                            }
                            @for lunch in lunches {
                                tr {
                                    td title=(lunch.name) { (lunch.name) }
                                    td.num { (rating(lunch.ole_magnus)) }
                                    td.num { (rating(lunch.mathias)) }
                                    td.num { (rating(lunch.sander)) }
                                    td.num { (average(lunch)) }
                                    td { (place(lunch.place.as_ref())) }
                                    td { (lunch.date) }
                                    td { (delete_lunch_form(lunch.id))}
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

fn average(lunch: &Lunch) -> Markup {
    html! {
        strong {
            @if let Some(average) = lunch.average() {
                (format!("{average:.1}"))
            } @else {
                "–"
            }
        }
    }
}

fn place(place: Option<&Place>) -> Markup {
    html! {
        @if let Some(place) = place {
            (place.as_str())
        } @else {
            "–"
        }
    }
}

fn delete_lunch_form(lunch_id: i64) -> Markup {
    html! {
        form method="post" action=(format!("/lunch/{}/delete", lunch_id))
            onsubmit="return confirm('Slette lunsjen?')" {
            button.delete type="submit" title="Slett" { "×" }
        }
    }
}
