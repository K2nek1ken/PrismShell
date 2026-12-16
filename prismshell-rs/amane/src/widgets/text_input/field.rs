use crate::Key;

// what a text input holds: its text, and where the cursor sits in it
#[derive(Clone, Default)]
pub struct Field {
    pub text: String,

    // counts letters, not bytes
    pub cursor: usize,
}

impl Field {
    // returns whether the text changed, moving the cursor alone does not count
    pub fn apply(&mut self, key: Key) -> bool {
        match key {
            Key::Character(letter) => self.insert(letter),
            Key::Space => self.insert(' '),
            Key::Backspace => self.erase(),
            // prismshell (patch 40): Delete removes the letter right of the cursor
            Key::Delete => self.erase_right(),
            Key::Left => self.move_to(self.cursor.saturating_sub(1)),
            Key::Right => self.move_to(self.cursor + 1),
            Key::Home => self.move_to(0),
            Key::End => self.move_to(self.length()),
            _ => false,
        }
    }

    /*
     * prismshell (patch 61): a field that holds several lines — Up and Down move between them keeping the column, Home and
     * End go to the line's edges; everything else is as in one line
     */
    pub fn apply_lines(&mut self, key: Key) -> bool {
        match key {
            Key::Up => self.move_vertical(false),
            Key::Down => self.move_vertical(true),
            Key::Home => {
                let (_, column) = self.line_col();

                self.move_to(self.cursor - column)
            }
            Key::End => {
                let (line, column) = self.line_col();

                let end = self.line_lengths()[line] - column;

                self.move_to(self.cursor + end)
            }
            other => self.apply(other),
        }
    }

    // prismshell (patch 61): inserts a whole text at the cursor (a paste), returns whether anything was inserted
    pub fn insert_text(&mut self, text: &str) -> bool {
        if text.is_empty() {
            return false;
        }

        let at = self.byte_index();

        self.text.insert_str(at, text);
        self.cursor += text.chars().count();

        true
    }

    // prismshell (patch 61): the cursor's line and its column in that line, both counted in letters
    pub fn line_col(&self) -> (usize, usize) {
        let mut left = self.cursor;

        for (line, length) in self.line_lengths().into_iter().enumerate() {
            // a line break counts as a letter, so the cursor at a line's end is still on that line
            if left <= length {
                return (line, left);
            }

            left -= length + 1;
        }

        (0, 0)
    }

    // prismshell (patch 61): how many letters each line holds, without the line break
    pub fn line_lengths(&self) -> Vec<usize> {
        self.text.split('\n').map(|line| line.chars().count()).collect()
    }

    fn move_vertical(&mut self, down: bool) -> bool {
        let lengths = self.line_lengths();
        let (line, column) = self.line_col();

        let target = if down {
            if line + 1 >= lengths.len() {
                return false;
            }

            line + 1
        } else {
            if line == 0 {
                return false;
            }

            line - 1
        };

        let before: usize = lengths[..target].iter().map(|length| length + 1).sum();

        self.cursor = before + column.min(lengths[target]);

        false
    }

    pub fn before_cursor(&self) -> String {
        self.text.chars().take(self.cursor).collect()
    }

    fn insert(&mut self, letter: char) -> bool {
        let at = self.byte_index();

        self.text.insert(at, letter);
        self.cursor += 1;

        true
    }

    // removes the letter left of the cursor
    fn erase(&mut self) -> bool {
        if self.cursor == 0 {
            return false;
        }

        self.cursor -= 1;

        let at = self.byte_index();

        self.text.remove(at);

        true
    }

    // prismshell (patch 40): removes the letter right of the cursor
    fn erase_right(&mut self) -> bool {
        if self.cursor >= self.length() {
            return false;
        }

        let at = self.byte_index();

        self.text.remove(at);

        true
    }

    fn move_to(&mut self, cursor: usize) -> bool {
        self.cursor = cursor.min(self.length());

        false
    }

    fn length(&self) -> usize {
        self.text.chars().count()
    }

    // a String is indexed by bytes, and one letter can take several
    fn byte_index(&self) -> usize {
        match self.text.char_indices().nth(self.cursor) {
            Some((index, _)) => index,
            None => self.text.len(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn moves_between_lines_and_pastes() {
        let mut field = Field::default();

        assert!(field.insert_text("X-Hwid: abc\nAccept-Language: ru\nA"));

        assert_eq!(field.line_col(), (2, 1));

        // Up keeps the column, and a shorter line takes the cursor to its end
        field.apply_lines(Key::Up);
        assert_eq!(field.line_col(), (1, 1));

        field.apply_lines(Key::End);
        assert_eq!(field.line_col(), (1, 19));

        field.apply_lines(Key::Up);
        assert_eq!(field.line_col(), (0, 11));

        // nothing above the first line, and nothing below the last
        assert!(!field.apply_lines(Key::Up));
        assert_eq!(field.line_col(), (0, 11));

        field.apply_lines(Key::Home);
        assert_eq!(field.line_col(), (0, 0));

        field.apply_lines(Key::Down);
        field.apply_lines(Key::Down);
        field.apply_lines(Key::Down);
        assert_eq!(field.line_col(), (2, 0));

        // a paste lands at the cursor, in letters rather than bytes
        let mut field = Field::default();

        field.insert_text("héllo");
        field.apply(Key::Left);
        field.insert_text("é\n");

        assert_eq!(field.text, "héllé\no");
        assert_eq!(field.line_col(), (1, 0));
    }

    #[test]
    fn edits_by_letter_not_by_byte() {
        let mut field = Field::default();

        for letter in "héllo".chars() {
            field.apply(Key::Character(letter));
        }

        field.apply(Key::Left);
        field.apply(Key::Left);
        field.apply(Key::Left);

        // the cursor sits after "hé", two letters but three bytes
        assert_eq!(field.before_cursor(), "hé");

        assert!(field.apply(Key::Backspace));
        assert_eq!(field.text, "hllo");

        assert!(!field.apply(Key::Home));
        assert!(!field.apply(Key::Backspace));

        field.apply(Key::End);
        field.apply(Key::Space);

        assert_eq!(field.text, "hllo ");
        assert_eq!(field.cursor, 5);
    }
}
