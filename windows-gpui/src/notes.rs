//! The work item's notes, edited the way Obsidian does it: every line shows as formatted Markdown
//! with its markers hidden, except the line holding the caret, which shows its raw Markdown so it
//! can be changed. The whole text stays in `inputs.notes`; the line being edited lives in
//! `inputs.note_line` and is written back on every keystroke.

use std::ops::Range;

use gpui_kit::component::input::{InputEvent, Textarea, TextareaState};
use gpui_kit::component::{Sizable as _, v_flex};
use gpui_kit::*;
use gpui_kit::prelude::FluentBuilder as _;

use crate::app::{Bold, Italic};
use crate::theme::{Palette, mix};

/// How one line of Markdown shows.
enum Line<'a> {
    Heading(u8, &'a str),
    Bullet(usize, &'a str),
    Task(usize, bool, &'a str),
    Numbered(usize, &'a str, &'a str),
    Quote(&'a str),
    Rule,
    Fence(&'a str),
    Code(&'a str),
    Text(&'a str),
}

fn indent_of(line: &str) -> (usize, &str) {
    let rest = line.trim_start_matches([' ', '\t']);
    let spaces: usize = line[..line.len() - rest.len()].chars().map(|c| if c == '\t' { 4 } else { 1 }).sum();
    (spaces / 2, rest)
}

fn classify(line: &str, in_code: bool) -> Line<'_> {
    let trimmed = line.trim_start();
    if trimmed.starts_with("```") {
        return Line::Fence(trimmed.trim_start_matches('`').trim());
    }
    if in_code {
        return Line::Code(line);
    }
    for (level, marker) in [(3u8, "### "), (2, "## "), (1, "# ")] {
        if let Some(rest) = trimmed.strip_prefix(marker) {
            return Line::Heading(level, rest);
        }
    }
    if trimmed.starts_with("####") {
        return Line::Heading(3, trimmed.trim_start_matches('#').trim_start());
    }
    let t = trimmed.trim_end();
    if t.len() >= 3 && (t.chars().all(|c| c == '-') || t.chars().all(|c| c == '*') || t.chars().all(|c| c == '_')) {
        return Line::Rule;
    }
    let (depth, rest) = indent_of(line);
    for marker in ["- ", "* ", "+ "] {
        if let Some(item) = rest.strip_prefix(marker) {
            for (done, check) in [(false, "[ ] "), (true, "[x] "), (true, "[X] ")] {
                if let Some(text) = item.strip_prefix(check) {
                    return Line::Task(depth, done, text);
                }
            }
            if item == "[ ]" || item == "[x]" {
                return Line::Task(depth, item == "[x]", "");
            }
            return Line::Bullet(depth, item);
        }
    }
    if let Some(dot) = rest.find(". ")
        && dot > 0
        && dot <= 3
        && rest[..dot].chars().all(|c| c.is_ascii_digit())
    {
        return Line::Numbered(depth, &rest[..dot], &rest[dot + 2..]);
    }
    if let Some(q) = trimmed.strip_prefix('>') {
        return Line::Quote(q.strip_prefix(' ').unwrap_or(q));
    }
    Line::Text(line)
}

/// Inline Markdown: the text with its markers taken out, and the styled ranges.
/// Links found are added to `links`: where their text is in the result, and their address.
fn inline(src: &str, palette: &Palette, links: &mut Vec<(Range<usize>, String)>) -> (String, Vec<(Range<usize>, HighlightStyle)>) {
    let mut out = String::with_capacity(src.len());
    let mut marks = Vec::new();
    let mut rest = src;
    while !rest.is_empty() {
        // Code spans first: nothing inside them is Markdown.
        if let Some(body) = rest.strip_prefix('`')
            && let Some(end) = body.find('`')
        {
            let start = out.len();
            out.push_str(&body[..end]);
            marks.push((
                start..out.len(),
                HighlightStyle {
                    background_color: Some(palette.text.opacity(0.08)),
                    color: Some(mix(palette.text, palette.danger, 0.45)),
                    ..Default::default()
                },
            ));
            rest = &body[end + 1..];
            continue;
        }
        let mut matched = false;
        for (marker, style) in [
            ("**", HighlightStyle { font_weight: Some(FontWeight::BOLD), ..Default::default() }),
            ("__", HighlightStyle { font_weight: Some(FontWeight::BOLD), ..Default::default() }),
            ("~~", HighlightStyle { strikethrough: Some(StrikethroughStyle { thickness: px(1.), color: None }), ..Default::default() }),
            ("==", HighlightStyle { background_color: Some(hsla(0.14, 0.95, 0.55, 0.35)), ..Default::default() }),
            ("*", HighlightStyle { font_style: Some(FontStyle::Italic), ..Default::default() }),
            ("_", HighlightStyle { font_style: Some(FontStyle::Italic), ..Default::default() }),
        ] {
            if let Some(body) = rest.strip_prefix(marker)
                && !body.starts_with(' ')
                && let Some(end) = body.find(marker)
                && end > 0
            {
                // The inside can hold more Markdown (bold in italic, code in bold…).
                let mut inner_links = Vec::new();
                let (text, inner) = inline(&body[..end], palette, &mut inner_links);
                let start = out.len();
                links.extend(inner_links.into_iter().map(|(r, url)| (r.start + start..r.end + start, url)));
                out.push_str(&text);
                marks.push((start..out.len(), style));
                marks.extend(inner.into_iter().map(|(r, s)| (r.start + start..r.end + start, s)));
                rest = &body[end + marker.len()..];
                matched = true;
                break;
            }
        }
        if matched {
            continue;
        }
        // [text](url) shows as the text, in the link color.
        if let Some(body) = rest.strip_prefix('[')
            && let Some(close) = body.find("](")
            && let Some(paren) = body[close + 2..].find(')')
        {
            let start = out.len();
            out.push_str(&body[..close]);
            links.push((start..out.len(), body[close + 2..close + 2 + paren].trim().to_string()));
            marks.push((
                start..out.len(),
                HighlightStyle {
                    color: Some(palette.accent),
                    underline: Some(UnderlineStyle { thickness: px(1.), color: Some(palette.accent.opacity(0.5)), wavy: false }),
                    ..Default::default()
                },
            ));
            rest = &body[close + 2 + paren + 1..];
            continue;
        }
        let ch = rest.chars().next().unwrap();
        out.push(ch);
        rest = &rest[ch.len_utf8()..];
    }
    (out, marks)
}

/// A line's text, formatted. Ctrl+click on a link opens it.
fn styled(src: &str, palette: &Palette) -> AnyElement {
    let mut links = Vec::new();
    let (text, marks) = inline(src, palette, &mut links);
    let text = StyledText::new(text).with_highlights(marks);
    if links.is_empty() {
        return text.into_any_element();
    }
    let ranges: Vec<Range<usize>> = links.iter().map(|(r, _)| r.clone()).collect();
    let id: SharedString = format!("note-links-{src}").into();
    InteractiveText::new(ElementId::Name(id), text)
        .on_click(ranges, move |ix, window, cx| {
            let m = window.modifiers();
            if (m.control || m.platform) && let Some((_, url)) = links.get(ix) {
                let url = if url.contains("://") || url.starts_with("mailto:") { url.clone() } else { format!("https://{url}") };
                cx.open_url(&url);
            }
        })
        .into_any_element()
}

/// The text size for a heading level, and for the body.
fn line_size(line: &str) -> (f32, FontWeight) {
    match classify(line, false) {
        Line::Heading(1, _) => (22., FontWeight::BOLD),
        Line::Heading(2, _) => (18., FontWeight::BOLD),
        Line::Heading(_, _) => (15.5, FontWeight::SEMIBOLD),
        _ => (14., FontWeight::NORMAL),
    }
}

/// What Enter carries over to the new line: the list marker, or nothing.
fn continuation(line: &str) -> Option<String> {
    let lead = &line[..line.len() - line.trim_start().len()];
    match classify(line, false) {
        Line::Task(..) => Some(format!("{lead}{}[ ] ", &line.trim_start()[..2])),
        Line::Bullet(..) => Some(format!("{lead}{}", &line.trim_start()[..2])),
        Line::Numbered(_, n, _) => Some(format!("{lead}{}. ", n.parse::<u32>().unwrap_or(0) + 1)),
        Line::Quote(_) => Some("> ".into()),
        _ => None,
    }
}

/// What the owner hears: the text changed, or editing ended (save now).
pub enum NotesEvent {
    Change,
    Blur,
    /// Up on the first line, or Shift+Tab: the owner puts the caret back in the title.
    ExitUp,
}

/// A Markdown note edited one line at a time (see the module doc). Used by the panel and the
/// full-size sheet.
pub struct NotesEditor {
    text: String,
    line: Entity<TextareaState>,
    edit: Option<usize>,
    /// The whole note is in the field, raw, because a selection reaches past one line. It goes
    /// back to one line once the selection is empty again.
    all: bool,
    /// A mouse drag selecting across lines: the byte the selection started at.
    drag: Option<usize>,
    /// The colors to draw with, set by the owner (the panel follows the project's look).
    pub palette: Palette,
    pub min_height: f32,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<NotesEvent> for NotesEditor {}

impl NotesEditor {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let line = cx.new(|cx| TextareaState::new(window, cx).auto_grow(1, 30));
        let view = cx.entity().downgrade();
        let subscriptions = vec![
            cx.subscribe_in(&line, window, |this, _, event: &InputEvent, window, cx| match event {
                InputEvent::Change => this.note_line_changed(window, cx),
                InputEvent::Blur => cx.defer_in(window, |this, window, cx| {
                    // Moving to another line refocuses the same field: only a real exit closes it.
                    if this.edit.is_some() && !this.line.focus_handle(cx).is_focused(window) {
                        this.leave_all(cx);
                        this.edit = None;
                        cx.emit(NotesEvent::Blur);
                        cx.notify();
                    }
                }),
                _ => {}
            }),
            // The selection of the whole note shrank to a caret: back to editing that one line.
            cx.observe_in(&line, window, |this, line, window, cx| {
                if this.all && this.drag.is_none() && line.read(cx).selected_range().is_empty() {
                    this.collapse_all(window, cx);
                }
            }),
            // Arrows, Backspace and Delete at a line's ends: key bindings run before key listeners,
            // so the field's own handling would win; an interceptor sees the key first.
            cx.intercept_keystrokes(move |event, window, cx| {
                let _ = view.update(cx, |this, cx| {
                    if this.edit.is_some() && this.line.focus_handle(cx).is_focused(window) && this.note_key(&event.keystroke, window, cx) {
                        cx.stop_propagation();
                    }
                });
            }),
        ];
        Self { text: String::new(), line, edit: None, all: false, drag: None, palette: Palette::of(cx), min_height: 150., _subscriptions: subscriptions }
    }

    /// Takes the keyboard at the start of the note (Tab or Down from the title).
    pub fn focus_start(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.edit_note_line(0, Some(0), window, cx);
    }

    pub fn value(&self) -> &str {
        &self.text
    }

    /// Replaces the whole note (another work item, or a reload), closing the line being edited.
    pub fn set_value(&mut self, text: impl Into<String>, cx: &mut Context<Self>) {
        self.text = text.into();
        self.leave_all(cx);
        self.edit = None;
        cx.notify();
    }

    fn note_lines(&self, _cx: &App) -> Vec<String> {
        self.text.split('\n').map(|l| l.trim_end_matches('\r').to_string()).collect()
    }

    /// Writes the lines back into the whole note.
    fn store_note_lines(&mut self, lines: &[String], _window: &mut Window, cx: &mut Context<Self>) {
        self.text = lines.join("\n");
        cx.emit(NotesEvent::Change);
        cx.notify();
    }

    /// Ctrl+B / Ctrl+I: wraps the selection in `marker`, or takes it off when it is already there.
    fn wrap(&mut self, marker: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit.is_none() {
            return cx.propagate();
        }
        self.line.update(cx, |s, cx| {
            let value = s.value().to_string();
            let range = s.selected_range();
            if let Some((replace, text, select)) = unwrap_marker(&value, range.clone(), marker.len()) {
                s.set_selected_range(replace, cx);
                s.replace(text, window, cx);
                s.set_selected_range(select, cx);
                return;
            }
            let start = range.start;
            let selected = s.selected_value().to_string();
            s.replace(format!("{marker}{selected}{marker}"), window, cx);
            let from = start + marker.len();
            s.set_selected_range(from..from + selected.len(), cx);
        });
    }

    /// Puts line `index` under the caret, at byte `caret` (clamped to the line).
    fn edit_note_line(&mut self, index: usize, caret: Option<usize>, window: &mut Window, cx: &mut Context<Self>) {
        let mut lines = self.note_lines(cx);
        if index >= lines.len() {
            lines.resize(index + 1, String::new());
            self.store_note_lines(&lines, window, cx);
        }
        let line = lines[index].clone();
        let mut at = caret.unwrap_or(line.len()).min(line.len());
        while !line.is_char_boundary(at) {
            at -= 1;
        }
        self.edit = Some(index);
        self.line.update(cx, |s, cx| {
            s.set_value(line, window, cx);
            s.set_selected_range(at..at, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    /// The line editor changed: write it back, and split it where Enter or a paste put line breaks.
    fn note_line_changed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.edit else { return };
        if self.all {
            let value = self.line.read(cx).value().replace("\r\n", "\n").replace('\r', "\n");
            self.text = value;
            cx.emit(NotesEvent::Change);
            return cx.notify();
        }
        let (value, cursor) = {
            let s = self.line.read(cx);
            (s.value().replace("\r\n", "\n").replace('\r', "\n"), s.cursor())
        };
        let mut lines = self.note_lines(cx);
        if index >= lines.len() {
            lines.resize(index + 1, String::new());
        }
        if !value.contains('\n') {
            lines[index] = value;
            return self.store_note_lines(&lines, window, cx);
        }
        let mut parts: Vec<String> = value.split('\n').map(str::to_string).collect();
        let last_break = value.rfind('\n').unwrap_or(0);
        let mut caret = cursor.saturating_sub(last_break + 1);
        // Enter on a list item starts the next item; on an empty item it ends the list.
        if parts.len() == 2 {
            if let Some(marker) = continuation(&parts[0]) {
                let empty_item = match classify(&parts[0], false) {
                    Line::Task(_, _, t) | Line::Bullet(_, t) | Line::Numbered(_, _, t) | Line::Quote(t) => t.trim().is_empty(),
                    _ => false,
                };
                if empty_item && parts[1].is_empty() {
                    parts = vec![String::new()];
                    caret = 0;
                } else {
                    parts[1] = format!("{marker}{}", parts[1]);
                    caret += marker.len();
                }
            }
        }
        let count = parts.len();
        let last = parts.last().cloned().unwrap_or_default();
        lines.splice(index..index + 1, parts);
        self.store_note_lines(&lines, window, cx);
        self.edit_note_line(index + count - 1, Some(caret.min(last.len())), window, cx);
    }

    /// Arrows, Backspace and Delete at a line's ends move to or join the next line.
    fn note_key(&mut self, keystroke: &Keystroke, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(index) = self.edit else { return false };
        let m = &keystroke.modifiers;
        if self.all {
            // The field moves the selection itself; Escape still closes the note.
            if keystroke.key == "escape" {
                self.leave_all(cx);
                self.edit = None;
                window.blur(cx);
                cx.emit(NotesEvent::Blur);
                cx.notify();
                return true;
            }
            return false;
        }
        if keystroke.key == "tab" && m.shift && !m.control && !m.alt {
            return self.exit_up(window, cx);
        }
        if (m.control || m.platform) && !m.alt && !m.shift && keystroke.key == "a" {
            let end = self.text.len();
            self.enter_all(0, end, window, cx);
            return true;
        }
        if m.shift && !m.control && !m.alt && !m.platform {
            return self.extend_across(index, keystroke.key.as_str(), window, cx);
        }
        if m.control || m.alt || m.platform || m.shift {
            return false;
        }
        let (value, cursor, has_selection) = {
            let s = self.line.read(cx);
            (s.value().to_string(), s.cursor(), !s.selected_range().is_empty())
        };
        let lines = self.note_lines(cx);
        match keystroke.key.as_str() {
            "up" if index == 0 => self.exit_up(window, cx),
            "up" if index > 0 => {
                self.edit_note_line(index - 1, Some(cursor), window, cx);
                true
            }
            "down" if index + 1 < lines.len() => {
                self.edit_note_line(index + 1, Some(cursor), window, cx);
                true
            }
            "left" if index > 0 && cursor == 0 && !has_selection => {
                self.edit_note_line(index - 1, None, window, cx);
                true
            }
            "right" if index + 1 < lines.len() && cursor == value.len() && !has_selection => {
                self.edit_note_line(index + 1, Some(0), window, cx);
                true
            }
            "backspace" if index > 0 && cursor == 0 && !has_selection => {
                let mut lines = lines;
                let current = lines.remove(index);
                let at = lines[index - 1].len();
                lines[index - 1].push_str(&current);
                self.store_note_lines(&lines, window, cx);
                self.edit_note_line(index - 1, Some(at), window, cx);
                true
            }
            "delete" if index + 1 < lines.len() && cursor == value.len() && !has_selection => {
                let mut lines = lines;
                let next = lines.remove(index + 1);
                lines[index].push_str(&next);
                self.store_note_lines(&lines, window, cx);
                self.edit_note_line(index, Some(cursor), window, cx);
                true
            }
            "escape" => {
                self.edit = None;
                window.blur(cx);
                cx.emit(NotesEvent::Blur);
                cx.notify();
                true
            }
            _ => false,
        }
    }

    /// Where line `index` starts in the whole note.
    fn line_start(&self, index: usize) -> usize {
        self.text.split('\n').take(index).map(|l| l.len() + 1).sum()
    }

    /// The selection of the line being edited, in the whole note: (anchor, head).
    fn line_selection(&self, index: usize, cx: &App) -> (usize, usize) {
        let s = self.line.read(cx);
        let range = s.selected_range();
        let start = self.line_start(index);
        let (anchor, head) = if s.is_selection_reversed() { (range.end, range.start) } else { (range.start, range.end) };
        (start + anchor, start + head)
    }

    /// Shift+arrow at the edge of the line: the selection goes on into the next or previous line.
    fn extend_across(&mut self, index: usize, key: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let lines = self.note_lines(cx);
        let (anchor, head) = self.line_selection(index, cx);
        let start = self.line_start(index);
        let column = head - start;
        let len = lines[index].len();
        let head = match key {
            "up" if index == 0 => 0,
            "up" => self.line_start(index - 1) + column.min(lines[index - 1].len()),
            "down" if index + 1 == lines.len() => self.text.len(),
            "down" => self.line_start(index + 1) + column.min(lines[index + 1].len()),
            "left" if column == 0 && index > 0 => start - 1,
            "right" if column == len && index + 1 < lines.len() => start + len + 1,
            _ => return false,
        };
        if head == anchor && (start..=start + len).contains(&head) {
            return false;
        }
        self.enter_all(anchor, head, window, cx);
        true
    }

    /// Puts the whole note in the field, selected from `anchor` to `head`.
    fn enter_all(&mut self, anchor: usize, head: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.edit.is_none() {
            self.edit = Some(0);
        }
        self.all = true;
        let text = self.text.clone();
        self.line.update(cx, |s, cx| {
            s.set_auto_grow(1, 4000, cx);
            s.set_value(text, window, cx);
            s.set_selected_range_with_direction(anchor.min(head)..anchor.max(head), head < anchor, cx);
            s.focus(window, cx);
        });
        cx.notify();
    }

    /// The selection is a caret again: edit the line it is on, Markdown shown everywhere else.
    fn collapse_all(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let caret = self.line.read(cx).cursor().min(self.text.len());
        let index = self.text[..caret].matches('\n').count();
        let column = caret - self.line_start(index);
        self.leave_all(cx);
        self.edit_note_line(index, Some(column), window, cx);
    }

    fn leave_all(&mut self, cx: &mut Context<Self>) {
        self.drag = None;
        if std::mem::take(&mut self.all) {
            self.line.update(cx, |s, cx| s.set_auto_grow(1, 30, cx));
        }
    }

    /// A mouse drag reaching past the line being edited selects across lines.
    fn drag_to(&mut self, position: Point<Pixels>, window: &mut Window, cx: &mut Context<Self>) {
        let Some(index) = self.edit else { return };
        let hit = self.line.read(cx).hit_test(position);
        let offset = match hit.map(|h| h.area) {
            Some(gpui_kit::component::input::InputHitArea::Text { offset, .. }) => Some(offset),
            _ => None,
        };
        if !self.all {
            // Still inside the line: the field drags its own selection.
            if offset.is_some() {
                return;
            }
            let (anchor, head) = self.line_selection(index, cx);
            self.enter_all(anchor, head, window, cx);
            self.drag = Some(anchor);
            return;
        }
        let Some(anchor) = self.drag else { return };
        if let Some(head) = offset {
            self.line.update(cx, |s, cx| s.set_selected_range_with_direction(anchor.min(head)..anchor.max(head), head < anchor, cx));
        }
    }

    fn end_drag(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.drag.take().is_some() && self.all && self.line.read(cx).selected_range().is_empty() {
            self.collapse_all(window, cx);
        }
    }

    fn exit_up(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        self.edit = None;
        window.blur(cx);
        cx.emit(NotesEvent::ExitUp);
        cx.notify();
        true
    }

    /// Ticks or unticks the checkbox on line `index` without opening it.
    fn toggle_note_task(&mut self, index: usize, window: &mut Window, cx: &mut Context<Self>) {
        let mut lines = self.note_lines(cx);
        let Some(line) = lines.get_mut(index) else { return };
        for (from, to) in [("[ ]", "[x]"), ("[x]", "[ ]"), ("[X]", "[ ]")] {
            if let Some(at) = line.find(from) {
                line.replace_range(at..at + 3, to);
                break;
            }
        }
        self.store_note_lines(&lines, window, cx);
        cx.emit(NotesEvent::Blur);
    }

    fn render_notes(&mut self, cx: &mut Context<Self>) -> impl IntoElement {
        let palette = &self.palette.clone();
        let lines = self.note_lines(cx);
        let empty = lines.len() == 1 && lines[0].is_empty() && self.edit.is_none();
        let mut in_code = false;
        let mut rows: Vec<AnyElement> = Vec::new();
        for (i, raw) in lines.iter().enumerate() {
            let kind = classify(raw, in_code);
            let is_fence = matches!(kind, Line::Fence(_));
            let code = in_code || is_fence;
            if is_fence {
                in_code = !in_code;
            }
            if self.edit == Some(i) {
                let (size, weight) = if code { (13., FontWeight::NORMAL) } else { line_size(raw) };
                rows.push(
                    div()
                        .w_full()
                        .text_size(px(size))
                        .font_weight(weight)
                        .when(code, |d| d.bg(palette.text.opacity(0.06)).px(px(8.)).font_family("Consolas"))
                        .child(
                            Textarea::new(&self.line)
                                .appearance(false)
                                .xsmall()
                                .mx(px(-4.))
                                .text_size(px(size))
                                .font_weight(weight)
                                .text_color(palette.text),
                        )
                        .into_any_element(),
                );
                continue;
            }
            let body = self.note_row(i, kind, palette, cx);
            rows.push(
                div()
                    .id(("note-line", i))
                    .w_full()
                    .cursor_text()
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, e: &MouseDownEvent, window, cx| {
                            cx.stop_propagation();
                            // Ctrl+click is for the line's links (see `styled`), not for editing.
                            if e.modifiers.control || e.modifiers.platform {
                                return;
                            }
                            // Shift+click on another line selects from the caret to it.
                            if e.modifiers.shift && let Some(index) = this.edit {
                                let (anchor, _) = this.line_selection(index, cx);
                                let start = this.line_start(i);
                                let head = if start > anchor { start + this.note_lines(cx)[i].len() } else { start };
                                return this.enter_all(anchor, head, window, cx);
                            }
                            this.edit_note_line(i, None, window, cx);
                        }),
                    )
                    .child(body)
                    .into_any_element(),
            );
        }
        if self.all {
            rows = vec![div()
                .w_full()
                .child(Textarea::new(&self.line).appearance(false).xsmall().mx(px(-4.)).text_size(px(14.)).text_color(palette.text))
                .into_any_element()];
        }
        let count = lines.len();
        v_flex()
            .key_context("NotesEditor")
            .on_mouse_move(cx.listener(|this, e: &MouseMoveEvent, window, cx| {
                if e.pressed_button == Some(MouseButton::Left) && this.line.focus_handle(cx).is_focused(window) {
                    this.drag_to(e.position, window, cx);
                }
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|this, _, window, cx| this.end_drag(window, cx)))
            .on_mouse_up_out(MouseButton::Left, cx.listener(|this, _, window, cx| this.end_drag(window, cx)))
            .on_action(cx.listener(|this, _: &Bold, window, cx| this.wrap("**", window, cx)))
            .on_action(cx.listener(|this, _: &Italic, window, cx| this.wrap("_", window, cx)))
            .w_full()
            .min_h(px(self.min_height))
            .text_size(px(14.))
            .line_height(rems(1.45))
            .text_color(palette.text)
            .when(empty, |d| {
                d.child(
                    div()
                        .id("note-placeholder")
                        .cursor_text()
                        .text_color(crate::theme::ghost(&palette))
                        .child("Add notes…")
                        .on_mouse_down(
                            MouseButton::Left,
                            cx.listener(|this, _, window, cx| {
                                cx.stop_propagation();
                                this.edit_note_line(0, None, window, cx);
                            }),
                        ),
                )
            })
            .when(!empty, |d| d.children(rows))
            // The space under the text opens the last line.
            .child(div().id("note-tail").flex_1().min_h(px(40.)).cursor_text().on_mouse_down(
                MouseButton::Left,
                cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.edit_note_line(count.saturating_sub(1), None, window, cx);
                }),
            ))
    }

    fn note_row(&self, i: usize, kind: Line<'_>, palette: &Palette, cx: &mut Context<Self>) -> AnyElement {
        let row = || div().w_full().flex().items_start().min_h(px(21.));
        match kind {
            Line::Heading(level, text) => {
                let (size, weight) = match level {
                    1 => (22., FontWeight::BOLD),
                    2 => (18., FontWeight::BOLD),
                    _ => (15.5, FontWeight::SEMIBOLD),
                };
                row().pt(px(if level == 1 { 6. } else { 4. })).text_size(px(size)).font_weight(weight).child(div().flex_1().min_w_0().child(styled(text, palette))).into_any_element()
            }
            Line::Bullet(depth, text) => row()
                .pl(px(depth as f32 * 18.))
                .child(div().w(px(18.)).flex_shrink_0().text_color(palette.muted).child("•"))
                .child(div().flex_1().min_w_0().child(styled(text, palette)))
                .into_any_element(),
            Line::Numbered(depth, n, text) => row()
                .pl(px(depth as f32 * 18.))
                .child(div().min_w(px(18.)).pr(px(4.)).flex_shrink_0().text_color(palette.muted).child(format!("{n}.")))
                .child(div().flex_1().min_w_0().child(styled(text, palette)))
                .into_any_element(),
            Line::Task(depth, done, text) => {
                let boxed = div()
                    .id(("note-check", i))
                    .mt(px(3.))
                    .mr(px(8.))
                    .size(px(15.))
                    .flex_shrink_0()
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .border_1()
                    .border_color(if done { palette.accent } else { palette.muted })
                    .when(done, |d| d.bg(palette.accent).child(crate::theme::icon(gpui_kit::assets::IconName::Check, 11., white())))
                    .on_mouse_down(
                        MouseButton::Left,
                        cx.listener(move |this, _, window, cx| {
                            cx.stop_propagation();
                            this.toggle_note_task(i, window, cx);
                        }),
                    );
                row()
                    .pl(px(depth as f32 * 18.))
                    .child(boxed)
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .when(done, |d| d.text_color(palette.muted).line_through())
                            .child(styled(text, palette)),
                    )
                    .into_any_element()
            }
            Line::Quote(text) => row()
                .child(div().w(px(3.)).mr(px(10.)).self_stretch().rounded(px(2.)).bg(palette.accent.opacity(0.6)))
                .child(div().flex_1().min_w_0().text_color(palette.muted).italic().child(styled(text, palette)))
                .into_any_element(),
            Line::Rule => row().items_center().h(px(21.)).child(div().w_full().h(px(1.)).bg(palette.muted.opacity(0.35))).into_any_element(),
            Line::Fence(lang) => row()
                .bg(palette.text.opacity(0.06))
                .px(px(8.))
                .text_size(px(11.))
                .text_color(palette.muted)
                .child(lang.to_string())
                .into_any_element(),
            Line::Code(text) => row()
                .bg(palette.text.opacity(0.06))
                .px(px(8.))
                .font_family("Consolas")
                .text_size(px(13.))
                .child(if text.is_empty() { " ".to_string() } else { text.to_string() })
                .into_any_element(),
            Line::Text(text) => row().child(div().flex_1().min_w_0().child(styled(text, palette))).into_any_element(),
        }
    }
}

impl Render for NotesEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.render_notes(cx)
    }
}

/// The run of `*` or `_` ending at `at` (backwards) or starting at `at` (forwards).
fn run(value: &str, at: usize, forward: bool) -> (usize, Option<char>) {
    let mut count = 0;
    let mut mark = None;
    let chars: Box<dyn Iterator<Item = char>> =
        if forward { Box::new(value[at..].chars()) } else { Box::new(value[..at].chars().rev()) };
    for c in chars {
        if (c == '*' || c == '_') && mark.is_none_or(|m| m == c) {
            mark = Some(c);
            count += 1;
        } else {
            break;
        }
    }
    (count, mark)
}

/// Whether runs of `before` and `after` marker characters hold a width-`w` emphasis: bold (2) is
/// in runs of 2 or 3, italic (1) in runs of 1 or 3.
fn holds(before: (usize, Option<char>), after: (usize, Option<char>), w: usize) -> bool {
    let ok = |n: usize| if w == 2 { n >= 2 } else { n % 2 == 1 };
    before.1.is_some() && before.1 == after.1 && ok(before.0) && ok(after.0)
}

/// Bold or italic already on the selection, around it or inside its ends: the range to replace,
/// the text without the markers, and the selection after.
pub fn unwrap_marker(value: &str, range: Range<usize>, w: usize) -> Option<(Range<usize>, String, Range<usize>)> {
    let (start, end) = (range.start, range.end);
    if holds(run(value, start, false), run(value, end, true), w) {
        let text = value[start..end].to_string();
        return Some((start - w..end + w, text, start - w..end - w));
    }
    let sel = &value[start..end];
    if sel.len() > 2 * w && holds(run(sel, 0, true), run(sel, sel.len(), false), w) {
        let text = sel[w..sel.len() - w].to_string();
        let len = text.len();
        return Some((range, text, start..start + len));
    }
    None
}
