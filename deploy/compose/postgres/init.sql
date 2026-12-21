-- Runs once, when the Postgres volume is created. The `votehub` database and user come
-- from POSTGRES_DB / POSTGRES_USER; Keycloak gets its own database.
CREATE DATABASE keycloak OWNER votehub;
