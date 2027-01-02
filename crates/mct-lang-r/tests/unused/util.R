used_helper <- function(x) {
  same_file_helper(x) + 1
}

same_file_helper <- function(x) {
  x * 2
}

global_unused <- function() {
  0
}

Account <- R6::R6Class("Account",
  public = list(balance = 0)
)

LegacyExporter <- R6::R6Class("LegacyExporter",
  public = list(export = function() 1)
)

mapped_by_position <- function(x) x + 1

mapped_by_name <- function(x) x - 1

mapped_by_pipe <- function(x) x * 3

piped_as_data <- function(x) x * 4
