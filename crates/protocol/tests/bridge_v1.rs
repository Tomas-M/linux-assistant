use protocol::{AssistantReply,ChatEvent,ChatRequest,ChatResponse,ContextUsage,Progress};
use serde::Deserialize;
use serde_json::{json,Value};

// Keep these text-chat envelopes independent of the current producer. Installed v1 readers
// ignore new progress metadata but reject unknown event types and extra fields inside reply.
#[derive(Debug,Deserialize,PartialEq)]
#[serde(tag="type",rename_all="snake_case")]
enum V1Event {
    Progress { progress:V1Progress },
    Complete { response:V1Response },
    Error { message:String,settled:bool,credits:Option<i64>,task_credits:Option<i64>,steering:Vec<Value>,progress:Option<V1Progress> },
}
#[derive(Debug,Deserialize,PartialEq)]
struct V1Progress { attempt:usize,activity:Option<String>,summaries:Vec<Value>,text:String,compacted:Option<Vec<String>>,requests:Vec<Value>,credits:Option<i64> }
#[derive(Debug,Deserialize,PartialEq)]
struct V1Response { reply:V1Reply,credits:i64,task_credits:Option<i64>,revision:usize,steering:Vec<Value>,progress:Option<V1Progress> }
#[derive(Debug,Deserialize,PartialEq)]
#[serde(deny_unknown_fields)]
struct V1Reply { text:String }

/// Read a v1 request without generation options, then decode today's events as an installed text client would.
#[test]
fn installed_v1_text_chat()->anyhow::Result<()> {
    let id="00000000-0000-4000-8000-000000000001";
    let request:ChatRequest=serde_json::from_value(json!({"bridge":{"api":1,"tools":[]},"task_id":id,"request_id":id,"conversation_id":id,
        "base":0,"platform":"linux","messages":[{"role":"user","text":"Hello"}],"commands_enabled":false,"cwd":"/tmp"}))?;
    assert_eq!(request.bridge.api,protocol::BRIDGE_API);
    assert_eq!(request.generation,Default::default());

    let progress=Progress { attempt:1,text:"Pracuji".into(),credits:Some(9),context:Some(ContextUsage { tokens:42,limit:Some(128000) }),..Default::default() };
    let old_progress=json!({"attempt":1,"summaries":[],"text":"Pracuji","requests":[],"credits":9});
    let response=ChatResponse { reply:AssistantReply { text:"Hotovo".into() },credits:8,task_credits:Some(2),revision:2,steering:vec![],progress:Some(progress.clone()) };
    let events=[
        (ChatEvent::Progress { progress:progress.clone() },json!({"type":"progress","progress":old_progress})),
        (ChatEvent::Complete { response },json!({"type":"complete","response":{"reply":{"text":"Hotovo"},"credits":8,"task_credits":2,"revision":2,"steering":[],"progress":old_progress}})),
        (ChatEvent::Error { message:"Interrupted".into(),settled:true,credits:Some(9),task_credits:Some(1),steering:vec![],progress:Some(progress) },
            json!({"type":"error","message":"Interrupted","settled":true,"credits":9,"task_credits":1,"steering":[],"progress":old_progress})),
    ];
    for (event,expected) in events {
        assert_eq!(serde_json::from_value::<V1Event>(serde_json::to_value(event)?)?,serde_json::from_value::<V1Event>(expected)?);
    }
    Ok(())
}
