//! HTML views.

use maud::{DOCTYPE, Markup, html};

use crate::domain::{Lunch, Place, Score};

const STYLE: &str = include_str!("./assets/style.css");

pub fn home(lunches: &[Lunch]) -> Markup {
    page(&html! {
        h1 { "Lunsj" }
        (lunch_form("/lunch", None, "Legg til"))
        @if lunches.is_empty() {
            p.empty { "Ingen lunsjer registrert ennå." }
        }
        ul.lunches {
            @for lunch in lunches {
                li {
                    div.head {
                        a.name href=(format!("/lunch/{}/edit", lunch.id)) { (lunch.name) }
                        (delete_lunch_form(lunch.id))
                    }
                    div.ratings {
                        div { span { "Ole Magnus" } span { (rating(lunch.ole_magnus)) } }
                        div { span { "Mathias" } span { (rating(lunch.mathias)) } }
                        div { span { "Sander" } span { (rating(lunch.sander)) } }
                        div { span { "Snitt" } span { (average(lunch)) } }
                    }
                    div.meta {
                        (place(lunch.place.as_ref())) " | " (lunch.date)
                    }
                }
            }
        }
    })
}

pub fn edit(lunch: &Lunch) -> Markup {
    page(&html! {
        h1 { "Endre lunsj" }
        (lunch_form(&format!("/lunch/{}", lunch.id), Some(lunch), "Lagre"))
        a href="/" { "Avbryt" }
    })
}

fn page(content: &Markup) -> Markup {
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
                main { (content) }
            }
        }
    }
}

/// The form for adding a lunch, or editing `lunch` when one is given.
fn lunch_form(action: &str, lunch: Option<&Lunch>, submit: &str) -> Markup {
    html! {
        form.lunch method="post" action=(action) {
            input type="text" name="name" placeholder="Navn på rett" required
                value=[lunch.map(|l| &l.name)];
            div.ratings {
                (rating_input("ole_magnus", "Ole Magnus", lunch.and_then(|l| l.ole_magnus)))
                (rating_input("mathias", "Mathias", lunch.and_then(|l| l.mathias)))
                (rating_input("sander", "Sander", lunch.and_then(|l| l.sander)))
            }
            select name="place" title="Sted" {
                option value="" { "Sted" }
                @for place in Place::ALL {
                    option value=(place.as_str())
                        selected[lunch.is_some_and(|l| l.place == Some(place))] {
                        (place.as_str())
                    }
                }
            }
            @if let Some(lunch) = lunch {
                input type="date" name="date" required value=(lunch.date);
            }
            button type="submit" { (submit) }
        }
    }
}

fn rating_input(name: &str, label: &str, value: Option<Score>) -> Markup {
    html! {
        label {
            (label)
            input type="number" name=(name) inputmode="numeric" min="1" max="100"
                value=[value];
        }
    }
}

fn rating(score: Option<Score>) -> Markup {
    html! {
        @if let Some(score) = score {
            (&score.value())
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
