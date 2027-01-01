// Compile next to the unmodified asked.rs from Leon.
#[path = "asked.rs"]
mod asked;

use asked::{AskedQuestion, QuestionAnswer, answers_message};

fn main() {
    let args: Vec<_> = std::env::args().skip(1).collect();
    let [yes, no, rest @ ..] = args.as_slice() else {
        panic!("missing choices")
    };
    assert_eq!(rest.len(), 6);
    let mut questions = vec![];
    let mut answers = vec![];
    for (number, pair) in (1u32..).zip(rest.chunks_exact(2)) {
        let title = pair[0].clone();
        questions.push(AskedQuestion {
            number,
            title: title.clone(),
            context: None,
            choices: vec![yes.clone(), no.clone()],
        });
        if !pair[1].is_empty() {
            assert!(questions.last().unwrap().offers(&pair[1]));
            answers.push(QuestionAnswer {
                number,
                title,
                choice: Some(pair[1].clone()),
                words: String::new(),
            });
        }
    }
    print!("{}", answers_message(&questions, &answers));
}
