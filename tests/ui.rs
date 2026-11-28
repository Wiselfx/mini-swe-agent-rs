use mini_swe_agent::{
    Json, Map, Result,
    agents::DefaultAgent,
    environments::LocalEnvironment,
    models::{DeterministicModel, DeterministicStyle},
    ui::{Footer, MessageView, PickerRow, Spinner, Tone, Ui},
};
use serde_json::json;
use std::{cell::RefCell, rc::Rc};

/// A front end that records the events it is handed instead of drawing them.
#[derive(Clone, Default)]
struct RecordingUi {
    log: Rc<RefCell<Vec<String>>>,
    answers: Rc<RefCell<Vec<String>>>,
}

impl RecordingUi {
    fn with_answers(answers: &[&str]) -> Self {
        Self {
            log: Rc::default(),
            answers: Rc::new(RefCell::new(
                answers.iter().map(|answer| (*answer).to_owned()).collect(),
            )),
        }
    }

    fn push(&self, entry: impl Into<String>) {
        self.log.borrow_mut().push(entry.into());
    }

    fn log(&self) -> String {
        self.log.borrow().join("\n")
    }
}

impl Ui for RecordingUi {
    fn rule(&mut self) {
        self.push("rule");
    }

    fn messages(&mut self, messages: &[Json], view: &MessageView) {
        for message in messages {
            self.push(format!(
                "message {} {} observations={} tool_calls={}",
                message["role"].as_str().unwrap_or(""),
                message["content"].as_str().unwrap_or(""),
                view.show_observations,
                view.show_tool_calls
            ));
        }
    }

    fn footer(&mut self, footer: &Footer) {
        self.push(format!("footer {} {}", footer.step, footer.messages));
    }

    fn line(&mut self, tone: Tone, text: &str) {
        let tone = match tone {
            Tone::Plain => "plain",
            Tone::Dim => "dim",
            Tone::Success => "success",
            Tone::Warning => "warning",
            Tone::Error => "error",
            Tone::Accent => "accent",
        };
        self.push(format!("{tone} {text}"));
    }

    fn read_line(&mut self, prompt: &str) -> Result<String> {
        self.push(format!("prompt {prompt}"));
        Ok(self.answers.borrow_mut().pop().unwrap_or_default())
    }

    fn picker(&mut self, title: &str, rows: &[PickerRow], prompt: &str) -> Result<Option<String>> {
        self.push(format!(
            "picker {title} {} current={}",
            rows.iter()
                .map(|row| row.label.as_str())
                .collect::<Vec<_>>()
                .join(","),
            rows.iter().filter(|row| row.current).count()
        ));
        self.push(format!("prompt {prompt}"));
        Ok(self
            .answers
            .borrow_mut()
            .pop()
            .filter(|answer| !answer.is_empty()))
    }

    fn actions(&mut self, commands: &[String]) {
        self.push(format!("actions {}", commands.join(" | ")));
    }

    fn spinner(&self, _label: &str) -> Spinner {
        Spinner::noop()
    }
}

fn deterministic(outputs: Vec<Json>) -> DeterministicModel {
    DeterministicModel::new(
        DeterministicStyle::Text,
        Map::from_iter([
            ("outputs".into(), json!(outputs)),
            ("cost_per_call".into(), json!(0.0)),
            ("model_kwargs".into(), json!({"reasoning_effort": "high"})),
        ]),
    )
}

fn output(content: &str, command: &str) -> Json {
    json!({"role":"assistant","content":content,"extra":{"actions":[{"command":command}],"cost":0.0,"timestamp":0.0}})
}

fn interactive_agent(outputs: Vec<Json>, ui: &RecordingUi, extra: Map) -> DefaultAgent {
    let config = Map::from_iter([
        ("system_template".into(), json!("s")),
        ("instance_template".into(), json!("{{task}}")),
        ("cost_limit".into(), json!(0.0)),
        ("confirm_exit".into(), json!(false)),
        ("show_observations".into(), json!(false)),
    ])
    .into_iter()
    .chain(extra)
    .collect();
    DefaultAgent::new(
        Box::new(deterministic(outputs)),
        Box::new(LocalEnvironment::new(Map::new())),
        config,
        true,
    )
    .with_ui(Box::new(ui.clone()))
}

#[test]
fn ui_receives_the_run_as_events() {
    let ui = RecordingUi::default();
    let mut agent = interactive_agent(
        vec![
            output("inspect", "echo hi"),
            output("finish", "echo COMPLETE_TASK_AND_SUBMIT_FINAL_OUTPUT"),
        ],
        &ui,
        Map::from_iter([("mode".into(), json!("yolo"))]),
    );
    agent.run("task".into(), None, Map::new()).unwrap();
    let log = ui.log();
    assert!(log.contains("rule"), "{log}");
    assert!(
        log.contains("message assistant inspect observations=false tool_calls=true"),
        "{log}"
    );
    assert!(log.contains("<returncode>0</returncode>"), "{log}");
    assert!(log.contains("footer 1 "), "{log}");
}

#[test]
fn confirmation_goes_through_the_ui_and_records_a_rejection() {
    let ui = RecordingUi::with_answers(&["that looks wrong"]);
    let mut agent = interactive_agent(
        vec![output("run", "rm -rf /tmp/nope")],
        &ui,
        Map::from_iter([("mode".into(), json!("confirm"))]),
    );
    assert!(agent.run("task".into(), None, Map::new()).is_err());
    let log = ui.log();
    assert!(log.contains("actions rm -rf /tmp/nope"), "{log}");
    assert!(
        log.contains("message user Commands not executed. The user rejected your commands"),
        "{log}"
    );
}

#[test]
fn preflight_picks_a_numbered_thinking_level() {
    let ui = RecordingUi::with_answers(&["2"]);
    let mut agent = interactive_agent(vec![], &ui, Map::new());
    agent.preflight().unwrap();
    assert_eq!(
        agent.model.config()["model_kwargs"]["reasoning_effort"],
        json!("medium")
    );
    let log = ui.log();
    assert!(
        log.contains("picker Thinking level: high,medium,low,minimal,none current=1"),
        "{log}"
    );
}
