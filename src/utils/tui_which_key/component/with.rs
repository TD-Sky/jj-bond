use enumflags2::BitFlag;
use ratatui::{
    buffer::Buffer,
    crossterm::event::{KeyEvent, MouseEvent},
    layout::Rect,
};
use ratzgo::core::Component;
use thin_cell::unsync::ThinCell;

use crate::utils::tui_which_key::{Fed, WhichKey};

/// What to do with a key that the state machine consumed: everything except `Ignored`, which
/// is handed straight to the wrapped component.
type OnFed<'a, Message, M> = Box<dyn FnMut(Fed<M>) -> Option<Message> + 'a>;

#[easy_ext::ext(ComponentWithWhichKey)]
pub impl<C, Message> C
where
    C: Component<Message>,
{
    fn which_key<'a, F>(self, which_key: ThinCell<WhichKey<F>>) -> WithWhichKey<'a, Message, C, F>
    where
        Self: Sized,
        F: BitFlag,
    {
        WithWhichKey {
            inner: self,
            which_key,
            on_fed: None,
        }
    }
}

pub struct WithWhichKey<'a, Message, C, M>
where
    M: BitFlag,
{
    inner: C,
    which_key: ThinCell<WhichKey<M>>,
    on_fed: Option<OnFed<'a, Message, M>>,
}

impl<Message, C, M> std::fmt::Debug for WithWhichKey<'_, Message, C, M>
where
    C: std::fmt::Debug,
    M: BitFlag,
{
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WithWhichKey")
            .field("inner", &self.inner)
            .field("on_fed", &self.on_fed.is_some())
            .finish_non_exhaustive()
    }
}

impl<'a, Message, C, M> WithWhichKey<'a, Message, C, M>
where
    M: BitFlag + PartialEq,
{
    /// Handle whatever [`WhichKey::feed`] made of a key.
    ///
    /// `Ignored` never reaches `f`: that key belongs to the wrapped component.
    pub fn on_fed<F>(mut self, f: F) -> Self
    where
        F: FnMut(Fed<M>) -> Option<Message> + 'a,
    {
        self.on_fed = Some(Box::new(f));
        self
    }
}

impl<Message, C, M> Component<Message> for WithWhichKey<'_, Message, C, M>
where
    C: Component<Message>,
    M: BitFlag + PartialEq,
{
    fn activity(&self) -> bool {
        self.inner.activity()
    }

    fn area(&self) -> Rect {
        self.inner.area()
    }

    fn set_area(&mut self, area: Rect) {
        self.inner.set_area(area);
    }

    fn handle_key(&mut self, key: &KeyEvent) -> Option<Message> {
        let fed = self.which_key.borrow().feed(key);

        match fed {
            Fed::Ignored => self.inner.handle_key(key),
            v => self.on_fed.as_mut().and_then(|f| f(v)),
        }
    }

    fn handle_mouse(&mut self, mouse: &MouseEvent) -> Option<Message> {
        self.inner.handle_mouse(mouse)
    }

    fn handle_paste(&mut self, content: &str) -> Option<Message> {
        self.inner.handle_paste(content)
    }

    fn adapt(&mut self, buf: &mut Buffer) {
        self.inner.adapt(buf);
    }
}
