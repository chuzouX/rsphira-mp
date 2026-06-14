use rsphira_mp_common::types::GameState;
use anyhow::Result;

/// Game state machine for managing state transitions
pub struct StateMachine;

impl StateMachine {
    /// Validate and perform a state transition
    pub fn transition(current: &GameState, next: &GameState) -> Result<()> {
        match (current, next) {
            // From SelectChart
            (GameState::SelectChart, GameState::WaitForReady) => Ok(()),
            (GameState::SelectChart, GameState::SelectChart) => Ok(()), // Allow staying

            // From WaitForReady
            (GameState::WaitForReady, GameState::Playing) => Ok(()),
            (GameState::WaitForReady, GameState::SelectChart) => Ok(()), // Allow going back
            (GameState::WaitForReady, GameState::WaitForReady) => Ok(()), // Allow staying

            // From Playing
            (GameState::Playing, GameState::Finished) => Ok(()),
            (GameState::Playing, GameState::SelectChart) => Ok(()), // Allow aborting

            // From Finished
            (GameState::Finished, GameState::SelectChart) => Ok(()),

            // Invalid transitions
            _ => anyhow::bail!(
                "Invalid state transition: {:?} -> {:?}",
                current,
                next
            ),
        }
    }

    /// Check if a state transition is valid
    pub fn can_transition(current: &GameState, next: &GameState) -> bool {
        Self::transition(current, next).is_ok()
    }

    /// Get the next expected state
    pub fn next_state(current: &GameState) -> Option<GameState> {
        match current {
            GameState::SelectChart => Some(GameState::WaitForReady),
            GameState::WaitForReady => Some(GameState::Playing),
            GameState::Playing => Some(GameState::Finished),
            GameState::Finished => Some(GameState::SelectChart),
        }
    }

    /// Check if the state allows players to join
    pub fn allows_join(state: &GameState) -> bool {
        matches!(state, GameState::SelectChart | GameState::WaitForReady)
    }

    /// Check if the state is in-game (should enter dangling on disconnect)
    pub fn is_in_game(state: &GameState) -> bool {
        matches!(state, GameState::Playing)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_valid_transitions() {
        // SelectChart -> WaitForReady
        assert!(StateMachine::can_transition(
            &GameState::SelectChart,
            &GameState::WaitForReady
        ));

        // WaitForReady -> Playing
        assert!(StateMachine::can_transition(
            &GameState::WaitForReady,
            &GameState::Playing
        ));

        // Playing -> Finished
        assert!(StateMachine::can_transition(
            &GameState::Playing,
            &GameState::Finished
        ));

        // Finished -> SelectChart
        assert!(StateMachine::can_transition(
            &GameState::Finished,
            &GameState::SelectChart
        ));
    }

    #[test]
    fn test_invalid_transitions() {
        // SelectChart -> Playing (skip WaitForReady)
        assert!(!StateMachine::can_transition(
            &GameState::SelectChart,
            &GameState::Playing
        ));

        // WaitForReady -> Finished (skip Playing)
        assert!(!StateMachine::can_transition(
            &GameState::WaitForReady,
            &GameState::Finished
        ));

        // Playing -> WaitForReady (backwards)
        assert!(!StateMachine::can_transition(
            &GameState::Playing,
            &GameState::WaitForReady
        ));
    }

    #[test]
    fn test_abort_transitions() {
        // Can abort from Playing back to SelectChart
        assert!(StateMachine::can_transition(
            &GameState::Playing,
            &GameState::SelectChart
        ));

        // Can go back from WaitForReady to SelectChart
        assert!(StateMachine::can_transition(
            &GameState::WaitForReady,
            &GameState::SelectChart
        ));
    }

    #[test]
    fn test_allows_join() {
        assert!(StateMachine::allows_join(&GameState::SelectChart));
        assert!(StateMachine::allows_join(&GameState::WaitForReady));
        assert!(!StateMachine::allows_join(&GameState::Playing));
        assert!(!StateMachine::allows_join(&GameState::Finished));
    }

    #[test]
    fn test_is_in_game() {
        assert!(!StateMachine::is_in_game(&GameState::SelectChart));
        assert!(!StateMachine::is_in_game(&GameState::WaitForReady));
        assert!(StateMachine::is_in_game(&GameState::Playing));
        assert!(!StateMachine::is_in_game(&GameState::Finished));
    }

    #[test]
    fn test_next_state() {
        assert_eq!(
            StateMachine::next_state(&GameState::SelectChart),
            Some(GameState::WaitForReady)
        );
        assert_eq!(
            StateMachine::next_state(&GameState::WaitForReady),
            Some(GameState::Playing)
        );
        assert_eq!(
            StateMachine::next_state(&GameState::Playing),
            Some(GameState::Finished)
        );
        assert_eq!(
            StateMachine::next_state(&GameState::Finished),
            Some(GameState::SelectChart)
        );
    }
}
