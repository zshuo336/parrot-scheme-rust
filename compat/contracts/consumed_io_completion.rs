use parrot_scheme_rust::{IoCompletion, IoReply};

fn complete_twice(completion: IoCompletion) {
    completion(Ok(IoReply::Written(1)));
    completion(Ok(IoReply::Written(1)));
}

fn main() {}
