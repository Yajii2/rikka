use std::collections::VecDeque;

use ade_thread::{Asking, Request, Response};

use crate::password_form::PasswordForm;
use crate::question_form::QuestionForm;
use crate::secret_form::SecretForm;

#[derive(Debug)]
pub enum AskForm {
    Questions(QuestionForm),
    Secrets(SecretForm),
    Password(PasswordForm),
}

impl AskForm {
    fn new(asking: Asking) -> Option<AskForm> {
        let id = asking.id();
        match asking.into_request() {
            Request::Questions(questions) => {
                QuestionForm::new(id, questions).map(AskForm::Questions)
            }
            Request::Secrets(asks) => SecretForm::new(id, asks).map(AskForm::Secrets),
            Request::Password(ask) => Some(AskForm::Password(PasswordForm::new(id, ask))),
        }
    }

    #[must_use]
    pub fn id(&self) -> u64 {
        match self {
            AskForm::Questions(form) => form.id(),
            AskForm::Secrets(form) => form.id(),
            AskForm::Password(form) => form.id(),
        }
    }

    fn is_filled(&self) -> bool {
        match self {
            AskForm::Questions(_) => false,
            AskForm::Secrets(form) => form.is_filled(),
            AskForm::Password(form) => form.is_filled(),
        }
    }

    fn into_response(self) -> Response {
        match self {
            AskForm::Questions(form) => Response::Selections(form.into_answers()),
            AskForm::Secrets(form) => form.into_response(),
            AskForm::Password(form) => form.into_response(),
        }
    }
}

#[derive(Debug, Default)]
pub struct QuestionQueue {
    open: Option<AskForm>,
    behind: VecDeque<Asking>,
}

impl QuestionQueue {
    pub fn open(&self) -> Option<&AskForm> {
        self.open.as_ref()
    }

    pub fn open_mut(&mut self) -> Option<&mut AskForm> {
        self.open.as_mut()
    }

    pub fn put(&mut self, asking: Asking) {
        if self.open.is_none() {
            self.open = AskForm::new(asking);
            return;
        }
        self.behind.push_back(asking);
    }

    pub fn withdraw(&mut self, id: u64) {
        self.behind.retain(|behind| behind.id() != id);
        if self.open.as_ref().is_some_and(|open| open.id() == id) {
            self.open = None;
            self.next();
        }
    }

    pub fn track(&mut self, asked: &[Asking]) {
        let is_tracked = |id: u64| asked.iter().any(|asking| asking.id() == id);
        self.behind.retain(|behind| is_tracked(behind.id()));
        if self
            .open
            .as_ref()
            .is_some_and(|open| !is_tracked(open.id()))
        {
            self.open = None;
        }
        for asking in asked {
            let known = self
                .open
                .as_ref()
                .is_some_and(|open| open.id() == asking.id())
                || self.behind.iter().any(|behind| behind.id() == asking.id());
            if !known {
                self.behind.push_back(asking.clone());
            }
        }
        if self.open.is_none() {
            self.next();
        }
    }

    pub fn ahead(&mut self) -> Option<(u64, Response)> {
        let Some(AskForm::Questions(form)) = self.open.as_mut() else {
            return None;
        };
        if form.ahead() {
            return None;
        }
        self.close()
    }

    pub fn give(&mut self) -> Option<(u64, Response)> {
        match self.open.as_ref() {
            Some(open) if open.is_filled() => self.close(),
            _ => None,
        }
    }

    pub fn decline(&mut self) -> Option<(u64, Response)> {
        let open = self.open.take()?;
        self.next();
        Some((open.id(), Response::Declined))
    }

    fn close(&mut self) -> Option<(u64, Response)> {
        let open = self.open.take()?;
        self.next();
        Some((open.id(), open.into_response()))
    }

    fn next(&mut self) {
        while let Some(behind) = self.behind.pop_front() {
            self.open = AskForm::new(behind);
            if self.open.is_some() {
                return;
            }
        }
    }
}
