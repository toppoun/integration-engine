-- Retrieval state per connection and resource. Registration creates one row for each
-- resource of the provider. resource is validated by the Rust Resource enum.
CREATE TABLE resource_states (
    connection_id UUID NOT NULL REFERENCES connections (connection_id) ON DELETE CASCADE,
    resource TEXT NOT NULL,
    last_attempt_at TIMESTAMPTZ(6),
    last_success_at TIMESTAMPTZ(6),
    last_error_code TEXT,
    last_error_message TEXT,
    PRIMARY KEY (connection_id, resource)
);
