use crate::error::AppError;

pub trait Validate {
    fn validate(&self) -> Result<(), AppError>;
}

/// Checks the length of a field, ignoring spaces at the start and end.
pub fn check_length(errors: &mut Vec<String>, field: &str, value: &str, min: usize, max: usize) {
    let len = value.trim().chars().count();

    if len < min {
        if min == 1 {
            errors.push(format!("{field} must not be empty"));
        } else {
            errors.push(format!("{field} must be at least {min} characters"));
        }
    } else if len > max {
        errors.push(format!("{field} must be at most {max} characters"));
    }
}

/// Turns the collected errors into a Result.
pub fn finish(errors: Vec<String>) -> Result<(), AppError> {
    if errors.is_empty() {
        Ok(())
    } else {
        Err(AppError::Validation(errors))
    }
}