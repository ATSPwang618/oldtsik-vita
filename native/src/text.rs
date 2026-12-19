#[derive(Clone, Debug, PartialEq)]
pub enum Run {
    Text(String, Option<String>),
    Wait(Option<f64>),
    Space(i32),
}
pub fn parse(text: &str) -> Result<Vec<Run>, String> {
    let mut runs = Vec::new();
    let mut color = None;
    let mut rest = text;
    while !rest.is_empty() {
        if let Some(start) = rest.find('{') {
            if start > 0 {
                runs.push(Run::Text(rest[..start].into(), color.clone()));
            }
            let end = rest[start..].find('}').ok_or("Unclosed text tag")? + start;
            let tag = &rest[start + 1..end];
            if let Some(c) = tag.strip_prefix("color=") {
                color = Some(c.into());
            } else if tag == "/color" {
                color = None;
            } else if tag == "w" {
                runs.push(Run::Wait(None));
            } else if let Some(t) = tag.strip_prefix("w=") {
                runs.push(Run::Wait(Some(t.parse().map_err(|_| "Invalid wait")?)));
            } else if let Some(t) = tag.strip_prefix("vspace=") {
                runs.push(Run::Space(t.parse().map_err(|_| "Invalid vspace")?));
            } else {
                return Err(format!("Unsupported text tag {tag}"));
            }
            rest = &rest[end + 1..];
        } else {
            runs.push(Run::Text(rest.into(), color.clone()));
            break;
        }
    }
    Ok(runs)
}
pub fn plain(text: &str) -> Result<String, String> {
    Ok(parse(text)?
        .into_iter()
        .filter_map(|r| {
            if let Run::Text(t, _) = r {
                Some(t)
            } else {
                None
            }
        })
        .collect())
}
/// Measurement and drawing use the same per-glyph advances; no trailing tracking.
pub fn tracked_width(text: &str, gap: i32, glyph_width: impl Fn(char) -> i32) -> i32 {
    text.chars()
        .enumerate()
        .map(|(i, c)| glyph_width(c) + if i > 0 { gap } else { 0 })
        .sum()
}
fn closing(c: char) -> bool {
    "，。！？；：、）》」』】〕〉…,.!?;:)]}％‰ぁぃぅぇぉっゃゅょァィゥェォッャュョー々".contains(c)
}
fn opening(c: char) -> bool {
    "（《「『【〔〈［｛([{“‘".contains(c)
}
fn legal_break(left: char, right: char) -> bool {
    !opening(left) && !closing(right)
}
pub fn wrap(text: &str, max_width: i32, measure: impl Fn(&str) -> i32) -> Vec<String> {
    wrap_lines(text, max_width, measure)
        .into_iter()
        .map(|(line, _)| line)
        .collect()
}
fn wrap_lines(text: &str, max_width: i32, measure: impl Fn(&str) -> i32) -> Vec<(String, bool)> {
    let mut out = Vec::new();
    for piece in text.split_inclusive('\n') {
        let (mut rest, hard_break) = piece
            .strip_suffix('\n')
            .map_or((piece, false), |s| (s, true));
        while !rest.is_empty() {
            let mut fitting_end = 0;
            let mut boundary = 0;
            let mut word_boundary = 0;
            let mut chars = rest.char_indices().peekable();
            while let Some((offset, c)) = chars.next() {
                let end = offset + c.len_utf8();
                if offset != 0 && measure(&rest[..end]) > max_width {
                    break;
                }
                fitting_end = end;
                if let Some(&(_, next)) = chars.peek().filter(|(_, next)| legal_break(c, *next)) {
                    boundary = end;
                    if !(c.is_ascii_alphanumeric() && next.is_ascii_alphanumeric()) {
                        word_boundary = end;
                    }
                }
            }
            if fitting_end == rest.len() {
                out.push((rest.to_owned(), hard_break));
                break;
            }
            // Prefer a legal word or punctuation boundary. When no single legal
            // boundary fits (e.g. a run of only closing punctuation), make progress
            // at a glyph boundary rather than growing unbounded past the margin.
            let end = [word_boundary, boundary, fitting_end]
                .into_iter()
                .find(|&n| n != 0)
                .unwrap();
            out.push((rest[..end].to_owned(), false));
            rest = &rest[end..];
        }
        if piece == "\n" {
            out.push((String::new(), true));
        }
    }
    out
}
#[derive(Clone, Debug, serde::Serialize, serde::Deserialize)]
pub struct Cursor {
    visible: usize,
    total: usize,
    markers: Vec<(usize, Option<f64>)>,
    marker: usize,
    waiting: bool,
    remaining: f64,
    credit: f64,
}
impl Cursor {
    pub fn new(text: &str) -> Result<Self, String> {
        let mut total = 0;
        let mut markers = Vec::new();
        for r in parse(text)? {
            match r {
                Run::Text(s, _) => total += s.chars().count(),
                Run::Wait(t) => markers.push((total, t)),
                Run::Space(_) => {}
            }
        }
        Ok(Self {
            visible: 0,
            total,
            markers,
            marker: 0,
            waiting: false,
            remaining: 0.0,
            credit: 0.0,
        })
    }
    pub fn validate_for(&self, text: &str) -> Result<(), String> {
        let expected = Self::new(text)?;
        if self.visible > self.total
            || self.total != expected.total
            || self.markers != expected.markers
            || self.marker > self.markers.len()
            || !self.remaining.is_finite()
            || !self.credit.is_finite()
            || self.credit < 0.0
            || self.credit > 1.0
        {
            return Err("Invalid saved text cursor".into());
        }
        if self.waiting
            && (self.marker >= self.markers.len() || self.visible < self.markers[self.marker].0)
        {
            return Err("Invalid saved inline wait".into());
        }
        Ok(())
    }
    pub fn visible(&self) -> usize {
        self.visible
    }
    pub fn finished(&self) -> bool {
        self.ready_at(self.total)
    }
    pub fn blocked_manually_at(&self, limit: usize) -> bool {
        self.waiting
            && self.remaining < 0.0
            && self
                .markers
                .get(self.marker)
                .is_some_and(|(at, _)| *at <= limit)
    }
    pub fn ready_at(&self, limit: usize) -> bool {
        let limit = limit.min(self.total);
        self.visible >= limit
            && self
                .markers
                .get(self.marker)
                .is_none_or(|(at, _)| *at > limit)
    }
    pub fn tick(&mut self, dt: f64, cps: f64) {
        self.tick_to(dt, cps, self.total);
    }
    pub fn tick_to(&mut self, dt: f64, cps: f64, limit: usize) {
        let limit = limit.min(self.total);
        let mut time = dt.max(0.0);
        for _ in 0..10000 {
            if self.waiting {
                if self.remaining < 0.0
                    || self
                        .markers
                        .get(self.marker)
                        .is_some_and(|(at, _)| *at > limit)
                {
                    return;
                }
                if time < self.remaining {
                    self.remaining -= time;
                    return;
                }
                time -= self.remaining;
                self.remaining = 0.0;
                self.waiting = false;
                self.marker += 1;
            }
            if let Some((at, wait)) = self.markers.get(self.marker) {
                if *at <= limit && self.visible >= *at {
                    self.waiting = true;
                    self.remaining = wait.unwrap_or(-1.0);
                    continue;
                }
            }
            if self.visible >= limit {
                return;
            }
            let needed = if cps <= 0.0 {
                0.0
            } else {
                (1.0 - self.credit) / cps
            };
            if time + 1e-9 < needed {
                self.credit += time * cps;
                return;
            }
            time = (time - needed).max(0.0);
            self.credit = 0.0;
            self.visible += 1;
        }
    }
    pub fn confirm(&mut self) -> bool {
        self.confirm_to(self.total)
    }
    pub fn confirm_to(&mut self, limit: usize) -> bool {
        let limit = limit.min(self.total);
        if let Some(&(at, wait)) = self.markers.get(self.marker).filter(|(at, _)| *at <= limit) {
            if self.waiting {
                self.waiting = false;
                self.remaining = 0.0;
                self.marker += 1;
            } else {
                self.visible = at;
                self.waiting = true;
                self.remaining = wait.unwrap_or(-1.0);
                self.credit = 0.0;
            }
            return false;
        }
        if self.visible < limit {
            self.visible = limit;
            self.credit = 0.0;
            return false;
        }
        true
    }
    pub fn reveal(&mut self) {
        self.visible = self.total;
        self.marker = self.markers.len();
        self.waiting = false;
    }
}
#[derive(Clone, Debug)]
pub struct Span {
    pub text: String,
    pub color: Option<String>,
}
#[derive(Clone, Debug, Default)]
pub struct StyledLine {
    pub spans: Vec<Span>,
    // Raw-character offsets of this line in the latest paragraph, excluding markup.
    pub reveal: Option<(usize, usize)>,
}
impl StyledLine {
    pub fn clipped(&self, visible: usize) -> Self {
        let Some((start, _)) = self.reveal else {
            return self.clone();
        };
        let mut remaining = visible.saturating_sub(start);
        let mut spans = Vec::new();
        for span in &self.spans {
            if remaining == 0 {
                break;
            }
            let text: String = span.text.chars().take(remaining).collect();
            remaining -= text.chars().count();
            spans.push(Span {
                text,
                color: span.color.clone(),
            });
        }
        Self {
            spans,
            reveal: self.reveal,
        }
    }
}
pub fn layout(
    paragraphs: &[String],
    max_width: i32,
    line_height: i32,
    last_visible: usize,
    measure: impl Fn(&str) -> i32,
) -> Result<Vec<StyledLine>, String> {
    let mut output = Vec::new();
    for (index, raw) in paragraphs.iter().enumerate() {
        let latest = index + 1 == paragraphs.len();
        let mut chars: Vec<(char, Option<String>, bool)> = Vec::new();
        let mut top_space = 0;
        for run in parse(raw)? {
            match run {
                Run::Text(s, color) => chars.extend(s.chars().map(|c| (c, color.clone(), true))),
                Run::Space(px) => {
                    let rows =
                        ((px.max(0) as f64 * 0.5) / line_height.max(1) as f64).round() as usize;
                    if chars.is_empty() {
                        top_space += rows;
                    } else {
                        chars.extend(std::iter::repeat_n(('\n', None, false), rows));
                    }
                }
                Run::Wait(_) => {}
            }
        }
        for _ in 0..top_space {
            output.push(StyledLine {
                reveal: latest.then_some((0, 0)),
                ..StyledLine::default()
            });
        }
        let plain: String = chars.iter().map(|c| c.0).collect();
        let wrapped = wrap_lines(&plain, max_width, &measure);
        let mut cursor = 0;
        let mut raw_offset = 0;
        for (line, hard_break) in wrapped {
            let start = raw_offset;
            let mut styled = StyledLine::default();
            for c in line.chars() {
                let (_, color, counted) = &chars[cursor];
                raw_offset += usize::from(*counted);
                cursor += 1;
                if let Some(last) = styled.spans.last_mut() {
                    if last.color == *color {
                        last.text.push(c);
                        continue;
                    }
                }
                styled.spans.push(Span {
                    text: c.to_string(),
                    color: color.clone(),
                });
            }
            if hard_break {
                raw_offset += usize::from(chars[cursor].2);
                cursor += 1;
            }
            styled.reveal = latest.then_some((start, raw_offset));
            output.push(styled.clipped(last_visible));
        }
    }
    Ok(output)
}
