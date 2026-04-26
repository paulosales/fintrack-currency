CREATE TABLE IF NOT EXISTS currencies (
    id   BIGINT NOT NULL AUTO_INCREMENT,
    code VARCHAR(10)  NOT NULL,
    name VARCHAR(200) NOT NULL,
    PRIMARY KEY (id),
    UNIQUE KEY currencies_code_idx (code) USING BTREE
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;

CREATE TABLE IF NOT EXISTS daily_currency_rates (
    id                 BIGINT NOT NULL AUTO_INCREMENT,
    date               DATE   NOT NULL,
    source_currency_id BIGINT NOT NULL,
    target_currency_id BIGINT NOT NULL,
    rate               DOUBLE NOT NULL,
    PRIMARY KEY (id),
    UNIQUE KEY rates_unique_idx (date, source_currency_id, target_currency_id) USING BTREE,
    CONSTRAINT fk_rates_source FOREIGN KEY (source_currency_id) REFERENCES currencies (id),
    CONSTRAINT fk_rates_target FOREIGN KEY (target_currency_id) REFERENCES currencies (id)
) ENGINE=InnoDB DEFAULT CHARSET=utf8mb4 COLLATE=utf8mb4_0900_ai_ci;
