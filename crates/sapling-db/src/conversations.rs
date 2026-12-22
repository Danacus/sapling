//! Role-played conversations: a fixed scene and the exchanges appended to it.

use crate::core::Core;
use crate::sql::{Error, Param, Result, Row};
use sapling_domain::events::{ConversationDeleted, Payload};
use sapling_domain::types::{
    Conversation, ConversationDetail, ConversationExchange, ConversationLearnerTurn,
    ConversationOutcome, ConversationScenario, ConversationSummary, ConversationTeacherTurn,
    TeacherRole,
};

fn conversation_from(row: &Row) -> Result<Conversation> {
    Ok(Conversation {
        id: row.text("id")?.to_owned(),
        scenario: row.json("scenario")?,
        topic: row.opt_text("topic")?.map(str::to_owned),
        created_at: row.f64("createdAt")?,
    })
}

impl Core {
    pub fn start_conversation(
        &self,
        scenario: ConversationScenario,
        topic: Option<String>,
    ) -> Result<String> {
        let id = self.new_id();
        let opener = scenario.opener.clone().map(|reply| {
            Payload::TurnAdded(ConversationExchange {
                conversation_id: id.clone(),
                index: 0.0,
                learner: None,
                teacher: ConversationTeacherTurn {
                    role: TeacherRole::Teacher,
                    reply,
                    translation: scenario.opener_translation.clone(),
                    actions: Vec::new(),
                    outcome: None,
                    outcome_note: None,
                },
            })
        });
        let mut facts = vec![Payload::ConversationStarted(Conversation {
            id: id.clone(),
            scenario,
            topic,
            created_at: self.now(),
        })];
        facts.extend(opener);
        self.commit_all(facts)?;
        Ok(id)
    }

    /// Appends after the latest exchange stored, whichever device wrote it.
    pub fn add_exchange(
        &self,
        conversation_id: &str,
        learner: ConversationLearnerTurn,
        teacher: ConversationTeacherTurn,
    ) -> Result<ConversationExchange> {
        let row = self
            .sql()
            .row(
                "SELECT (SELECT coalesce(max(idx) + 1, 0) FROM conversationTurns
                         WHERE conversationId = c.id) AS next
                 FROM conversations c WHERE c.id = ?",
                &[Param::text(conversation_id)],
            )?
            .ok_or_else(|| Error("That conversation was deleted.".into()))?;
        let exchange = ConversationExchange {
            conversation_id: conversation_id.to_owned(),
            index: row.f64("next")?,
            learner: Some(learner),
            teacher,
        };
        self.commit(Payload::TurnAdded(exchange.clone()))?;
        Ok(exchange)
    }

    pub fn get_conversations(&self) -> Result<Vec<ConversationSummary>> {
        self.query(
            "SELECT c.id, c.scenario, c.topic, c.createdAt,
                    count(t.idx) AS turnCount, max(t.at) AS lastTurnAt,
                    (SELECT json_extract(t2.teacher, '$.outcome')
                     FROM conversationTurns t2
                     WHERE t2.conversationId = c.id
                       AND json_extract(t2.teacher, '$.outcome') IS NOT NULL
                     ORDER BY t2.idx DESC LIMIT 1) AS outcome
             FROM conversations c
             LEFT JOIN conversationTurns t ON t.conversationId = c.id
             GROUP BY c.id
             ORDER BY c.createdAt DESC",
            &[],
        )?
        .iter()
        .map(|row| {
            Ok(ConversationSummary {
                conversation: conversation_from(row)?,
                turn_count: row.f64("turnCount")?,
                last_turn_at: row.opt_f64("lastTurnAt")?,
                outcome: row.opt_named("outcome", ConversationOutcome::from_name)?,
            })
        })
        .collect()
    }

    pub fn get_conversation(&self, id: &str) -> Result<Option<ConversationDetail>> {
        let Some(row) = self.sql().row(
            "SELECT * FROM conversations WHERE id = ?",
            &[Param::text(id)],
        )?
        else {
            return Ok(None);
        };
        let exchanges = self
            .query(
                "SELECT idx, learner, teacher FROM conversationTurns
                 WHERE conversationId = ? ORDER BY idx",
                &[Param::text(id)],
            )?
            .iter()
            .map(|turn| {
                Ok(ConversationExchange {
                    conversation_id: id.to_owned(),
                    index: turn.f64("idx")?,
                    learner: turn.opt_json("learner")?,
                    teacher: turn.json("teacher")?,
                })
            })
            .collect::<Result<_>>()?;
        Ok(Some(ConversationDetail {
            conversation: conversation_from(&row)?,
            exchanges,
        }))
    }

    pub fn delete_conversation(&self, id: &str) -> Result<()> {
        self.commit(Payload::ConversationDeleted(ConversationDeleted {
            conversation_id: id.to_owned(),
        }))
    }
}
