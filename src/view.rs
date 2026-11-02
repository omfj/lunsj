//! HTML views.

use chrono::{DateTime, Local, Utc};
use maud::{DOCTYPE, Markup, html};

use crate::domain::{Dish, Lunch, Place, Score};

const STYLE: &str = include_str!("./assets/style.css");

/// How the menu sync from Izy is doing, shown in the footer.
pub struct SyncStatus {
    /// Whether the menu can be refreshed by hand right now.
    pub can_refresh: bool,
    /// When the menu was last synced, if ever.
    pub last_sync: Option<DateTime<Utc>>,
}

/// `sync` is `None` when the menu isn't synced at all, which hides the footer.
pub fn home(lunches: &[Lunch], dishes: &[Dish], sync: Option<&SyncStatus>) -> Markup {
    page(&html! {
        h1 { "Lunsj" }
        (todays_dishes(dishes))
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
        @if let Some(sync) = sync {
            footer {
                @if let Some(last_sync) = sync.last_sync {
                    span { "Meny sist oppdatert " (format_last_sync(last_sync)) }
                }
                form method="post" action="/dishes/refresh" {
                    button type="submit" disabled[!sync.can_refresh]
                        title=[(!sync.can_refresh).then_some("Kan oppdateres hvert 15. minutt")] {
                        "Oppdater meny"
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

fn todays_dishes(dishes: &[Dish]) -> Markup {
    html! {
        @if !dishes.is_empty() {
            section.dishes {
                h2 { "Dagens meny" }
                @for place in Place::ALL {
                    @let at_place: Vec<&Dish> = dishes.iter().filter(|d| d.place == Some(place)).collect();
                    @if !at_place.is_empty() {
                        div.place {
                            span { (place.as_str()) }
                            @for dish in at_place {
                                button.dish type="button" data-name=(dish.name)
                                    data-place=(place.as_str()) { (dish.name) }
                            }
                        }
                    }
                }
            }
            script { (maud::PreEscaped(FILL_DISH_SCRIPT)) }
        }
    }
}

const FILL_DISH_SCRIPT: &str = r"
document.querySelectorAll('button.dish').forEach((button) => {
  button.addEventListener('click', () => {
    const form = document.querySelector('form.lunch');
    form.elements.name.value = button.dataset.name;
    form.elements.place.value = button.dataset.place;
    form.elements.ole_magnus.focus();
  });
});
";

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

/// The time of day when `at` was today, otherwise the date and time, in local time.
fn format_last_sync(at: DateTime<Utc>) -> String {
    let at = at.with_timezone(&Local);
    if at.date_naive() == Local::now().date_naive() {
        format!("kl. {}", at.format("%H:%M"))
    } else {
        at.format("%d.%m. kl. %H:%M").to_string()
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
