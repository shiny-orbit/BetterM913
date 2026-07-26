use std::collections::HashMap;

use crate::models::{MacroAction, MouseButton};

const MAX_SOURCE_BYTES: usize = 100_000;
const MAX_EXPANDED_ACTIONS: usize = 2_048;
const MAX_REPEAT_COUNT: usize = 1_000;
const MAX_NESTING: usize = 16;

#[derive(Debug)]
struct ScriptLine {
    number: usize,
    tokens: Vec<String>,
}

pub fn compile(source: &str) -> Result<Vec<MacroAction>, String> {
    if source.trim().is_empty() {
        return Err("The macro script is empty.".into());
    }
    if source.len() > MAX_SOURCE_BYTES {
        return Err("The macro script is too long (maximum 100,000 bytes).".into());
    }

    let lines = source
        .lines()
        .enumerate()
        .map(|(index, line)| tokenize_line(index + 1, line))
        .collect::<Result<Vec<_>, _>>()?;
    let mut cursor = 0;
    let mut variables = HashMap::new();
    let actions = compile_block(&lines, &mut cursor, &mut variables, false, 0)?;
    if cursor != lines.len() {
        return Err(line_error(lines[cursor].number, "unexpected closing brace"));
    }
    if actions.is_empty() {
        return Err("The macro script does not contain an action.".into());
    }
    Ok(actions)
}

fn tokenize_line(number: usize, input: &str) -> Result<ScriptLine, String> {
    let mut tokens = Vec::new();
    let mut current = String::new();
    let mut quoted = false;
    let mut escaped = false;

    for character in input.chars() {
        if escaped {
            current.push(match character {
                'n' => '\n',
                'r' => '\r',
                't' => '\t',
                other => other,
            });
            escaped = false;
            continue;
        }
        if quoted && character == '\\' {
            escaped = true;
            continue;
        }
        if character == '"' {
            quoted = !quoted;
            continue;
        }
        if !quoted && (character == '#' || (character == '/' && current.ends_with('/'))) {
            if character == '/' {
                current.pop();
                if !current.trim().is_empty() {
                    tokens.push(current.trim().to_owned());
                }
            } else if !current.trim().is_empty() {
                tokens.push(current.trim().to_owned());
            }
            break;
        }
        if !quoted && character.is_whitespace() {
            if !current.is_empty() {
                tokens.push(std::mem::take(&mut current));
            }
        } else {
            current.push(character);
        }
    }
    if escaped {
        return Err(line_error(number, "unfinished escape sequence"));
    }
    if quoted {
        return Err(line_error(number, "unfinished string literal"));
    }
    if !current.is_empty() {
        tokens.push(current);
    }

    Ok(ScriptLine { number, tokens })
}

fn compile_block(
    lines: &[ScriptLine],
    cursor: &mut usize,
    variables: &mut HashMap<String, String>,
    nested: bool,
    depth: usize,
) -> Result<Vec<MacroAction>, String> {
    if depth > MAX_NESTING {
        return Err("Macro script nesting is too deep (maximum 16 levels).".into());
    }

    let mut actions = Vec::new();
    while *cursor < lines.len() {
        let line = &lines[*cursor];
        *cursor += 1;
        if line.tokens.is_empty() {
            continue;
        }
        if line.tokens == ["}"] {
            if nested {
                return Ok(actions);
            }
            return Err(line_error(line.number, "unexpected closing brace"));
        }

        let keyword = line.tokens[0].to_ascii_lowercase();
        match keyword.as_str() {
            "repeat" | "loop" => {
                let (count, has_brace) = repeat_header(line)?;
                if !has_brace {
                    return Err(line_error(line.number, "repeat blocks must end with '{'"));
                }
                let mut body_variables = variables.clone();
                let body = compile_block(lines, cursor, &mut body_variables, true, depth + 1)?;
                if !previous_nonempty_is_closing(lines, *cursor) {
                    return Err(line_error(line.number, "repeat block is missing '}'"));
                }
                for _ in 0..count {
                    extend_actions(&mut actions, body.clone(), line.number)?;
                }
            }
            "if" => {
                if line.tokens.last().map(String::as_str) != Some("{") {
                    return Err(line_error(line.number, "if blocks must end with '{'"));
                }
                let condition = evaluate_condition(
                    &line.tokens[1..line.tokens.len() - 1],
                    variables,
                    line.number,
                )?;
                let mut branch_variables = variables.clone();
                let body = compile_block(lines, cursor, &mut branch_variables, true, depth + 1)?;
                if !previous_nonempty_is_closing(lines, *cursor) {
                    return Err(line_error(line.number, "if block is missing '}'"));
                }
                if condition {
                    *variables = branch_variables;
                    extend_actions(&mut actions, body, line.number)?;
                }
            }
            "let" | "set" => define_variable(line, variables)?,
            "delay" | "sleep" | "wait" => {
                let milliseconds = parse_duration(line, 1)?;
                extend_actions(
                    &mut actions,
                    vec![MacroAction::Delay { milliseconds }],
                    line.number,
                )?;
            }
            "key" | "press" => {
                let keys = parse_keys(line, variables)?;
                extend_actions(
                    &mut actions,
                    vec![MacroAction::KeyCombo { keys }],
                    line.number,
                )?;
            }
            "text" | "type" => {
                let text = parse_text(line, variables)?;
                extend_actions(&mut actions, vec![MacroAction::Text { text }], line.number)?;
            }
            "mouse" => {
                let action = parse_mouse(line, variables)?;
                extend_actions(&mut actions, vec![action], line.number)?;
            }
            "click" => {
                let action = parse_click(line, variables)?;
                extend_actions(&mut actions, vec![action], line.number)?;
            }
            "wheel" => {
                let action = parse_wheel(line, variables)?;
                extend_actions(&mut actions, vec![action], line.number)?;
            }
            "launch" => {
                let executable = token_value(line, 1, variables, "program path")?;
                if executable.trim().is_empty() {
                    return Err(line_error(line.number, "program path cannot be empty"));
                }
                let arguments = line.tokens[2..]
                    .iter()
                    .map(|argument| interpolate(argument, variables, line.number))
                    .collect::<Result<Vec<_>, _>>()?;
                extend_actions(
                    &mut actions,
                    vec![MacroAction::Launch {
                        executable,
                        arguments,
                    }],
                    line.number,
                )?;
            }
            "profile" => {
                let profile_id = token_value(line, 1, variables, "profile id")?;
                extend_actions(
                    &mut actions,
                    vec![MacroAction::Profile { profile_id }],
                    line.number,
                )?;
            }
            "disabled" | "noop" => {}
            _ => {
                return Err(line_error(
                    line.number,
                    &format!("unknown command '{}'; see the script help", line.tokens[0]),
                ))
            }
        }
    }

    if nested {
        return Err("Macro script block is missing '}'.".into());
    }
    Ok(actions)
}

fn previous_nonempty_is_closing(lines: &[ScriptLine], cursor: usize) -> bool {
    lines[..cursor]
        .iter()
        .rev()
        .find(|line| !line.tokens.is_empty())
        .is_some_and(|line| line.tokens == ["}"])
}

fn repeat_header(line: &ScriptLine) -> Result<(usize, bool), String> {
    if line.tokens.len() != 3 || line.tokens[2] != "{" {
        return Err(line_error(line.number, "use 'repeat <count> {'"));
    }
    let count = line.tokens[1]
        .parse::<usize>()
        .map_err(|_| line_error(line.number, "repeat count must be a whole number"))?;
    if !(1..=MAX_REPEAT_COUNT).contains(&count) {
        return Err(line_error(
            line.number,
            "repeat count must be between 1 and 1,000",
        ));
    }
    Ok((count, true))
}

fn evaluate_condition(
    tokens: &[String],
    variables: &HashMap<String, String>,
    line: usize,
) -> Result<bool, String> {
    if tokens.len() == 1 {
        let value = condition_value(&tokens[0], variables, line)?;
        return match value.to_ascii_lowercase().as_str() {
            "true" | "yes" | "on" | "1" => Ok(true),
            "false" | "no" | "off" | "0" => Ok(false),
            _ => Err(line_error(
                line,
                "if expects true, false, or a boolean variable",
            )),
        };
    }
    if tokens.len() == 3 && tokens[1] == "==" {
        return Ok(condition_value(&tokens[0], variables, line)?
            == condition_value(&tokens[2], variables, line)?);
    }
    if tokens.len() == 3 && tokens[1] == "!=" {
        return Ok(condition_value(&tokens[0], variables, line)?
            != condition_value(&tokens[2], variables, line)?);
    }
    Err(line_error(
        line,
        "if supports a boolean value or 'value == value'",
    ))
}

fn condition_value(
    value: &str,
    variables: &HashMap<String, String>,
    line: usize,
) -> Result<String, String> {
    variables
        .get(value)
        .cloned()
        .map(Ok)
        .unwrap_or_else(|| interpolate(value, variables, line))
}

fn define_variable(
    line: &ScriptLine,
    variables: &mut HashMap<String, String>,
) -> Result<(), String> {
    if line.tokens.len() < 3 {
        return Err(line_error(line.number, "use 'let name = value'"));
    }
    let name = line.tokens[1].trim();
    if !name.chars().enumerate().all(|(index, character)| {
        if index == 0 {
            character == '_' || character.is_ascii_alphabetic()
        } else {
            character == '_' || character.is_ascii_alphanumeric()
        }
    }) {
        return Err(line_error(
            line.number,
            "variable names may contain letters, digits, and '_'",
        ));
    }
    let start = usize::from(line.tokens[2] == "=");
    if line.tokens.len() <= 2 + start {
        return Err(line_error(line.number, "variable value is missing"));
    }
    let value = line.tokens[2 + start..].join(" ");
    variables.insert(name.to_owned(), value);
    Ok(())
}

fn parse_duration(line: &ScriptLine, index: usize) -> Result<u64, String> {
    let raw = line
        .tokens
        .get(index)
        .ok_or_else(|| line_error(line.number, "duration is missing"))?;
    let (number, multiplier) = if let Some(value) = raw.strip_suffix("ms") {
        (value, 1u64)
    } else if let Some(value) = raw.strip_suffix('s') {
        (value, 1_000u64)
    } else {
        (raw.as_str(), 1u64)
    };
    let milliseconds = number
        .parse::<u64>()
        .ok()
        .and_then(|value| value.checked_mul(multiplier))
        .ok_or_else(|| {
            line_error(
                line.number,
                "duration must be a whole number in milliseconds or seconds",
            )
        })?;
    if milliseconds > 86_400_000 {
        return Err(line_error(line.number, "duration cannot exceed 24 hours"));
    }
    Ok(milliseconds)
}

fn parse_keys(
    line: &ScriptLine,
    variables: &HashMap<String, String>,
) -> Result<Vec<String>, String> {
    if line.tokens.len() < 2 {
        return Err(line_error(line.number, "key combination is missing"));
    }
    let mut keys = Vec::new();
    for token in &line.tokens[1..] {
        let token = interpolate(token, variables, line.number)?;
        keys.extend(
            token
                .split('+')
                .filter(|key| !key.is_empty())
                .map(|key| key.to_ascii_uppercase()),
        );
    }
    if keys.is_empty() {
        return Err(line_error(line.number, "key combination is empty"));
    }
    Ok(keys)
}

fn parse_text(line: &ScriptLine, variables: &HashMap<String, String>) -> Result<String, String> {
    if line.tokens.len() < 2 {
        return Err(line_error(line.number, "text is missing"));
    }
    line.tokens[1..]
        .iter()
        .map(|token| interpolate(token, variables, line.number))
        .collect::<Result<Vec<_>, _>>()
        .map(|parts| parts.join(" "))
}

fn parse_mouse(
    line: &ScriptLine,
    variables: &HashMap<String, String>,
) -> Result<MacroAction, String> {
    match line
        .tokens
        .get(1)
        .map(|value| value.to_ascii_lowercase())
        .as_deref()
    {
        Some("click") => parse_click(line, variables),
        Some("wheel") => parse_wheel(line, variables),
        _ => Err(line_error(line.number, "mouse expects 'click' or 'wheel'")),
    }
}

fn parse_click(
    line: &ScriptLine,
    variables: &HashMap<String, String>,
) -> Result<MacroAction, String> {
    let offset = usize::from(line.tokens[0].eq_ignore_ascii_case("mouse"));
    let button = parse_mouse_button(line, 1 + offset, variables)?;
    let clicks = match line.tokens.get(2 + offset) {
        Some(value) => interpolate(value, variables, line.number)?
            .parse::<u8>()
            .map_err(|_| line_error(line.number, "click count must be a whole number"))?,
        None => 1,
    };
    if !(1..=10).contains(&clicks) {
        return Err(line_error(
            line.number,
            "click count must be between 1 and 10",
        ));
    }
    Ok(MacroAction::MouseClick { button, clicks })
}

fn parse_wheel(
    line: &ScriptLine,
    variables: &HashMap<String, String>,
) -> Result<MacroAction, String> {
    let offset = usize::from(line.tokens[0].eq_ignore_ascii_case("mouse"));
    let first = 1 + offset;
    let mut horizontal = false;
    let mut delta_index = first;
    if line
        .tokens
        .get(first)
        .is_some_and(|value| value.eq_ignore_ascii_case("horizontal"))
    {
        horizontal = true;
        delta_index += 1;
    } else if line
        .tokens
        .get(first)
        .is_some_and(|value| value.eq_ignore_ascii_case("vertical"))
    {
        delta_index += 1;
    }
    let delta = token_value(line, delta_index, variables, "wheel delta")?
        .parse::<i32>()
        .map_err(|_| line_error(line.number, "wheel delta must be a whole number"))?;
    Ok(MacroAction::MouseWheel { delta, horizontal })
}

fn parse_mouse_button(
    line: &ScriptLine,
    index: usize,
    variables: &HashMap<String, String>,
) -> Result<MouseButton, String> {
    let value = token_value(line, index, variables, "mouse button")?;
    match value.to_ascii_lowercase().as_str() {
        "left" => Ok(MouseButton::Left),
        "right" => Ok(MouseButton::Right),
        "middle" => Ok(MouseButton::Middle),
        "x1" | "back" => Ok(MouseButton::X1),
        "x2" | "forward" => Ok(MouseButton::X2),
        _ => Err(line_error(
            line.number,
            "mouse button must be left, right, middle, x1, or x2",
        )),
    }
}

fn token_value(
    line: &ScriptLine,
    index: usize,
    variables: &HashMap<String, String>,
    label: &str,
) -> Result<String, String> {
    line.tokens
        .get(index)
        .ok_or_else(|| line_error(line.number, &format!("{label} is missing")))
        .and_then(|value| interpolate(value, variables, line.number))
}

fn interpolate(
    value: &str,
    variables: &HashMap<String, String>,
    line: usize,
) -> Result<String, String> {
    let mut result = String::new();
    let mut remainder = value;
    while let Some(start) = remainder.find("${") {
        result.push_str(&remainder[..start]);
        let end = remainder[start + 2..]
            .find('}')
            .ok_or_else(|| line_error(line, "unfinished variable reference"))?
            + start
            + 2;
        let name = &remainder[start + 2..end];
        let replacement = variables
            .get(name)
            .ok_or_else(|| line_error(line, &format!("unknown variable '{name}'")))?;
        result.push_str(replacement);
        remainder = &remainder[end + 1..];
    }
    result.push_str(remainder);
    Ok(result)
}

fn extend_actions(
    actions: &mut Vec<MacroAction>,
    next: Vec<MacroAction>,
    line: usize,
) -> Result<(), String> {
    if actions.len().saturating_add(next.len()) > MAX_EXPANDED_ACTIONS {
        return Err(line_error(
            line,
            "script expands to more than 2,048 actions",
        ));
    }
    actions.extend(next);
    Ok(())
}

fn line_error(line: usize, message: &str) -> String {
    format!("Line {line}: {message}.")
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn compiles_commands_variables_and_nested_repeat() {
        let actions = compile(
            r#"
                let name = "Ada"
                repeat 2 {
                    key CTRL+SHIFT+S
                    text "Hello ${name}"
                    delay 25ms
                }
            "#,
        )
        .unwrap();
        assert_eq!(actions.len(), 6);
        assert!(matches!(actions[0], MacroAction::KeyCombo { .. }));
        assert!(matches!(actions[1], MacroAction::Text { ref text } if text == "Hello Ada"));
    }

    #[test]
    fn supports_mouse_aliases_and_conditions() {
        let actions = compile(
            r#"
                let enabled = true
                if enabled == true {
                    click x1 2
                    wheel horizontal -120
                }
            "#,
        )
        .unwrap();
        assert!(matches!(
            actions[0],
            MacroAction::MouseClick {
                button: MouseButton::X1,
                clicks: 2
            }
        ));
        assert!(matches!(
            actions[1],
            MacroAction::MouseWheel {
                delta: -120,
                horizontal: true
            }
        ));
    }

    #[test]
    fn rejects_missing_block_and_unknown_command() {
        assert!(compile("repeat 2 {\ntext \"x\"\n").is_err());
        assert!(compile("explode now")
            .unwrap_err()
            .contains("unknown command"));
    }
}
