#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum BoneTool {
    #[default]
    Select,
    Box,
    Rotate,
    Move,
}
