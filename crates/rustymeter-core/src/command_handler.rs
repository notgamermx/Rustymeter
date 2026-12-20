//! Rainmeter `!Bang` and command-line string parser & dispatcher.

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Bang {
    Refresh,
    RefreshApp,
    Redraw,
    Update,
    SetUpdate,
    Hide,
    Show,
    Toggle,
    HideFade,
    ShowFade,
    ToggleFade,
    HideMeter,
    ShowMeter,
    ToggleMeter,
    MoveMeter,
    UpdateMeter,
    DisableMouseAction,
    ClearMouseAction,
    EnableMouseAction,
    ToggleMouseAction,
    DisableMeasure,
    EnableMeasure,
    ToggleMeasure,
    PauseMeasure,
    UnpauseMeasure,
    TogglePauseMeasure,
    UpdateMeasure,
    CommandMeasure,
    PluginBang,
    ShowBlur,
    HideBlur,
    ToggleBlur,
    AddBlur,
    RemoveBlur,
    ActivateConfig,
    DeactivateConfig,
    ToggleConfig,
    Move,
    SetWindowPosition,
    SetAnchor,
    SetZoomFactor,
    ZPos,
    ClickThrough,
    Draggable,
    SnapEdges,
    FadeDuration,
    KeepOnScreen,
    AutoSelectScreen,
    SetTransparency,
    SetVariable,
    SetOption,
    RefreshGroup,
    UpdateGroup,
    RedrawGroup,
    HideGroup,
    ShowGroup,
    ToggleGroup,
    HideFadeGroup,
    ShowFadeGroup,
    ToggleFadeGroup,
    HideMeterGroup,
    ShowMeterGroup,
    ToggleMeterGroup,
    UpdateMeterGroup,
    DisableMeasureGroup,
    EnableMeasureGroup,
    ToggleMeasureGroup,
    PauseMeasureGroup,
    UnpauseMeasureGroup,
    TogglePauseMeasureGroup,
    UpdateMeasureGroup,
    CommandMeasureGroup,
    DeactivateConfigGroup,
    ZPosGroup,
    ClickThroughGroup,
    DraggableGroup,
    SnapEdgesGroup,
    SetFadeDurationGroup,
    KeepOnScreenGroup,
    AutoSelectScreenGroup,
    SetTransparencyGroup,
    SetVariableGroup,
    SetOptionGroup,
    WriteKeyValue,
    LoadLayout,
    SetClip,
    SendKey,
    SetWallpaper,
    About,
    Debug,
    Manage,
    SkinMenu,
    SkinCustomMenu,
    TrayMenu,
    ResetStats,
    Log,
    Quit,
    Restart,
    EditSkin,
    Delay,
    Unknown(String),
}

impl Bang {
    pub fn from_name(name: &str) -> Self {
        let lower = name.trim().trim_start_matches('!').to_ascii_lowercase();
        match lower.as_str() {
            "refresh" | "rainmeterrefresh" => Self::Refresh,
            "refreshapp" | "rainmeterrefreshapp" => Self::RefreshApp,
            "redraw" | "rainmeterredraw" => Self::Redraw,
            "update" | "rainmeterupdate" => Self::Update,
            "setupdate" => Self::SetUpdate,
            "hide" | "rainmeterhide" => Self::Hide,
            "show" | "rainmetershow" => Self::Show,
            "toggle" | "rainmetertoggle" => Self::Toggle,
            "hidefade" => Self::HideFade,
            "showfade" => Self::ShowFade,
            "togglefade" => Self::ToggleFade,
            "hidemeter" | "rainmeterhidemeter" => Self::HideMeter,
            "showmeter" | "rainmetershowmeter" => Self::ShowMeter,
            "togglemeter" | "rainmetertogglemeter" => Self::ToggleMeter,
            "movemeter" => Self::MoveMeter,
            "updatemeter" => Self::UpdateMeter,
            "disablemouseaction" => Self::DisableMouseAction,
            "clearmouseaction" => Self::ClearMouseAction,
            "enablemouseaction" => Self::EnableMouseAction,
            "togglemouseaction" => Self::ToggleMouseAction,
            "disablemeasure" => Self::DisableMeasure,
            "enablemeasure" => Self::EnableMeasure,
            "togglemeasure" => Self::ToggleMeasure,
            "pausemeasure" => Self::PauseMeasure,
            "unpausemeasure" => Self::UnpauseMeasure,
            "togglepausemeasure" => Self::TogglePauseMeasure,
            "updatemeasure" => Self::UpdateMeasure,
            "commandmeasure" | "pluginbang" => Self::CommandMeasure,
            "showblur" => Self::ShowBlur,
            "hideblur" => Self::HideBlur,
            "toggleblur" => Self::ToggleBlur,
            "addblur" => Self::AddBlur,
            "removeblur" => Self::RemoveBlur,
            "activateconfig" => Self::ActivateConfig,
            "deactivateconfig" => Self::DeactivateConfig,
            "toggleconfig" => Self::ToggleConfig,
            "move" => Self::Move,
            "setwindowposition" => Self::SetWindowPosition,
            "setanchor" => Self::SetAnchor,
            "setzoomfactor" => Self::SetZoomFactor,
            "zpos" => Self::ZPos,
            "clickthrough" => Self::ClickThrough,
            "draggable" => Self::Draggable,
            "snapedges" => Self::SnapEdges,
            "fadeduration" => Self::FadeDuration,
            "keeponscreen" => Self::KeepOnScreen,
            "autoselectscreen" => Self::AutoSelectScreen,
            "settransparency" => Self::SetTransparency,
            "setvariable" => Self::SetVariable,
            "setoption" => Self::SetOption,
            "refreshgroup" => Self::RefreshGroup,
            "updategroup" => Self::UpdateGroup,
            "redrawgroup" => Self::RedrawGroup,
            "hidegroup" => Self::HideGroup,
            "showgroup" => Self::ShowGroup,
            "togglegroup" => Self::ToggleGroup,
            "hidefadegroup" => Self::HideFadeGroup,
            "showfadegroup" => Self::ShowFadeGroup,
            "togglefadegroup" => Self::ToggleFadeGroup,
            "hidemetergroup" => Self::HideMeterGroup,
            "showmetergroup" => Self::ShowMeterGroup,
            "togglemetergroup" => Self::ToggleMeterGroup,
            "updatemetergroup" => Self::UpdateMeterGroup,
            "disablemeasuregroup" => Self::DisableMeasureGroup,
            "enablemeasuregroup" => Self::EnableMeasureGroup,
            "togglemeasuregroup" => Self::ToggleMeasureGroup,
            "pausemeasuregroup" => Self::PauseMeasureGroup,
            "unpausemeasuregroup" => Self::UnpauseMeasureGroup,
            "togglepausemeasuregroup" => Self::TogglePauseMeasureGroup,
            "updatemeasuregroup" => Self::UpdateMeasureGroup,
            "commandmeasuregroup" => Self::CommandMeasureGroup,
            "deactivateconfiggroup" => Self::DeactivateConfigGroup,
            "zposgroup" => Self::ZPosGroup,
            "clickthroughgroup" => Self::ClickThroughGroup,
            "draggablegroup" => Self::DraggableGroup,
            "snapedgesgroup" => Self::SnapEdgesGroup,
            "setfadedurationgroup" => Self::SetFadeDurationGroup,
            "keeponscreengroup" => Self::KeepOnScreenGroup,
            "autoselectscreengroup" => Self::AutoSelectScreenGroup,
            "settransparencygroup" => Self::SetTransparencyGroup,
            "setvariablegroup" => Self::SetVariableGroup,
            "setoptiongroup" => Self::SetOptionGroup,
            "writekeyvalue" => Self::WriteKeyValue,
            "loadlayout" => Self::LoadLayout,
            "setclip" => Self::SetClip,
            "sendkey" => Self::SendKey,
            "setwallpaper" => Self::SetWallpaper,
            "about" => Self::About,
            "debug" => Self::Debug,
            "manage" => Self::Manage,
            "skinmenu" => Self::SkinMenu,
            "skincustommenu" => Self::SkinCustomMenu,
            "traymenu" => Self::TrayMenu,
            "resetstats" => Self::ResetStats,
            "log" => Self::Log,
            "quit" => Self::Quit,
            "restart" => Self::Restart,
            "editskin" => Self::EditSkin,
            "delay" => Self::Delay,
            other => Self::Unknown(other.to_owned()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ParsedCommand {
    Bang { bang: Bang, args: Vec<String> },
    Shell { target: String, args: String },
}

/// Parses Rainmeter action strings such as:
/// `[!SetVariable Foo "bar baz"][!UpdateMeter *][!Redraw]` or `["taskmgr.exe"]`.
pub fn parse_commands(input: &str) -> Vec<ParsedCommand> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return Vec::new();
    }
    let mut cmds = Vec::new();
    if !trimmed.contains('[') {
        if trimmed.starts_with('!') {
            let parts = split_args(trimmed);
            if let Some((first, rest)) = parts.split_first() {
                cmds.push(ParsedCommand::Bang {
                    bang: Bang::from_name(first),
                    args: rest.to_vec(),
                });
            }
        } else {
            let parts = split_args(trimmed);
            if let Some((first, rest)) = parts.split_first() {
                cmds.push(ParsedCommand::Shell {
                    target: first.clone(),
                    args: rest.join(" "),
                });
            }
        }
        return cmds;
    }

    let chars: Vec<char> = trimmed.chars().collect();
    let mut i = 0;
    while i < chars.len() {
        if chars[i] == '[' {
            let mut depth = 1usize;
            let mut in_quote = false;
            let start = i + 1;
            i += 1;
            while i < chars.len() && depth > 0 {
                let c = chars[i];
                if c == '"' {
                    in_quote = !in_quote;
                } else if !in_quote {
                    if c == '[' {
                        depth += 1;
                    } else if c == ']' {
                        depth -= 1;
                    }
                }
                i += 1;
            }
            if depth == 0 {
                let inner: String = chars[start..i - 1].iter().collect();
                let inner_t = inner.trim();
                if inner_t.starts_with('!') {
                    let parts = split_args(inner_t);
                    if let Some((first, rest)) = parts.split_first() {
                        cmds.push(ParsedCommand::Bang {
                            bang: Bang::from_name(first),
                            args: rest.to_vec(),
                        });
                    }
                } else if !inner_t.is_empty() {
                    let parts = split_args(inner_t);
                    if let Some((first, rest)) = parts.split_first() {
                        cmds.push(ParsedCommand::Shell {
                            target: first.clone(),
                            args: rest.join(" "),
                        });
                    }
                }
                continue;
            }
        }
        i += 1;
    }
    cmds
}

pub fn split_args(input: &str) -> Vec<String> {
    let mut out = Vec::new();
    let mut cur = String::new();
    let mut in_quote = false;
    let mut chars = input.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            // Rainmeter triple-quote escaping `"""`
            if in_quote && chars.peek() == Some(&'"') {
                let mut clone = chars.clone();
                clone.next();
                if clone.peek() == Some(&'"') {
                    chars.next();
                    chars.next();
                    cur.push('"');
                    continue;
                }
            }
            in_quote = !in_quote;
        } else if c.is_whitespace() && !in_quote {
            if !cur.is_empty() {
                out.push(std::mem::take(&mut cur));
            }
        } else {
            cur.push(c);
        }
    }
    if !cur.is_empty() {
        out.push(cur);
    }
    out
}

/// Parses relative/absolute bang integer arguments like `100`, `+20r`, `-5r`.
pub fn parse_bang_int(arg: &str, allow_relative: bool) -> Option<(i32, bool)> {
    let t = arg.trim();
    if t.is_empty() {
        return None;
    }
    let relative = allow_relative && (t.ends_with('r') || t.ends_with('R') || t.starts_with('+') || t.starts_with('-'));
    let cleaned = t.trim_end_matches(['r', 'R']);
    let val = cleaned.parse::<f64>().ok()? as i32;
    Some((val, relative))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_multi_bangs_and_shell() {
        let cmds = parse_commands("[!SetVariable Foo \"bar baz\"][!HideMeter meterA][!Redraw]");
        assert_eq!(cmds.len(), 3);
        assert_eq!(
            cmds[0],
            ParsedCommand::Bang {
                bang: Bang::SetVariable,
                args: vec!["Foo".into(), "bar baz".into()],
            }
        );
        assert_eq!(
            cmds[1],
            ParsedCommand::Bang {
                bang: Bang::HideMeter,
                args: vec!["meterA".into()],
            }
        );
        let shell = parse_commands("[\"taskmgr.exe\"]");
        assert_eq!(
            shell[0],
            ParsedCommand::Shell { target: "taskmgr.exe".into(), args: String::new() }
        );
    }
}
