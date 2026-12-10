-- Operations an API key may perform on a connection, one row per permission. Inserting a row
-- grants it and deleting the row withdraws it. A key with no row for a connection has no
-- access to it. Rows of revoked or expired keys are kept for inspection.
CREATE TABLE api_key_permissions (
    api_key_id UUID NOT NULL
        REFERENCES api_keys (api_key_id) ON DELETE CASCADE,
    connection_id UUID NOT NULL
        REFERENCES connections (connection_id) ON DELETE CASCADE,
    permission TEXT NOT NULL,
    PRIMARY KEY (api_key_id, connection_id, permission),
    CHECK (permission IN ('read', 'refresh'))
);
