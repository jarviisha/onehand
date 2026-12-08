//! A lead's answer to a question its worker's agent asks: which picks and
//! words it comes to on the card, or why it is refused. A permission is never
//! the lead's: it stays the person's.

use super::turns::{held_by_lead, Last};
use crate::acp::{ElicitField, ElicitKind};
use crate::chat::drive::AskAnswer;
use crate::chat::{Chat, ChatItem};

/// What `answers`, one per question in order, come to on the question card
/// at `card` of the worker on `chat`; or why the lead may not answer it.
pub fn answer_plan(
    chat: &Chat,
    last: &Last,
    card: usize,
    answers: &[String],
) -> Result<Vec<AskAnswer>, String> {
    held_by_lead(chat, last)?;
    if matches!(chat.items.get(card), Some(ChatItem::Permission(p)) if p.resolved.is_none()) {
        return Err(format!(
            "card {card} is a permission: the person's to answer"
        ));
    }
    let ask = chat
        .ask_at(card)
        .ok_or_else(|| format!("no question waits as card {card}"))?;
    let fields = &ask.req.fields;
    if answers.len() != fields.len() {
        let n = fields.len();
        let (questions, answers) = match n {
            1 => ("1 question".to_string(), "1 answer".to_string()),
            n => (format!("{n} questions"), format!("{n} answers")),
        };
        return Err(format!("card {card} asks {questions}: give {answers}"));
    }
    let mut out = Vec::new();
    for (index, (field, answer)) in fields.iter().zip(answers).enumerate() {
        out.extend(one(index, field, answer.trim())?);
    }
    Ok(out)
}

/// What `answer` comes to on question `index`, `field`: its choices by
/// label or value, any case, else its free text where it takes one. A
/// multi-select takes several, separated by commas.
fn one(index: usize, field: &ElicitField, answer: &str) -> Result<Vec<AskAnswer>, String> {
    if answer.is_empty() {
        return Err(format!("the answer to question {} is empty", index + 1));
    }
    let typed = || {
        vec![AskAnswer::Type {
            field: index,
            text: answer.to_string(),
        }]
    };
    let choices = field.kind.choices();
    let find = |said: &str| {
        choices.iter().position(|choice| {
            choice.label.eq_ignore_ascii_case(said) || choice.value.eq_ignore_ascii_case(said)
        })
    };
    let picked: Option<Vec<usize>> = match &field.kind {
        ElicitKind::Text => return Ok(typed()),
        ElicitKind::Select(_) => find(answer).map(|option| vec![option]),
        ElicitKind::MultiSelect(_) => answer.split(',').map(|said| find(said.trim())).collect(),
    };
    match (picked, field.custom_key.is_some()) {
        (Some(options), _) => Ok(options
            .into_iter()
            .map(|option| AskAnswer::Pick {
                field: index,
                option,
            })
            .collect()),
        (None, true) => Ok(typed()),
        (None, false) => Err(format!(
            "`{answer}` is not one of: {}",
            choices
                .iter()
                .map(|choice| choice.label.as_str())
                .collect::<Vec<_>>()
                .join(" | ")
        )),
    }
}

/// What a lead's note says of the first question waiting on `chat`, after
/// the worker's name; `None` when none waits.
pub fn question_note(chat: &Chat) -> Option<String> {
    let (card, ask) = chat.pending_asks().into_iter().next()?;
    let fields: Vec<String> = (ask.req.fields.iter())
        .map(|field| {
            let named = (field.title.as_deref())
                .or(field.description.as_deref())
                .unwrap_or(&field.key);
            let choices: Vec<&str> = (field.kind.choices().iter())
                .map(|choice| choice.label.as_str())
                .collect();
            match choices.is_empty() {
                true => format!("{named}: free text"),
                false => format!("{named}: {}", choices.join(" | ")),
            }
        })
        .collect();
    Some(format!(
        "asks, card {card}: {} {}. Answer it with answer_question, or leave it to the person.",
        ask.req.message.trim(),
        fields.join("; ")
    ))
}

#[cfg(test)]
mod tests;
