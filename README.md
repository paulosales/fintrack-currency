# currency-service

A Rust/Axum microservice that provides currency information and exchange rates for the Fintrack platform. Exchange rates are lazily loaded from [openexchangerates.org](https://openexchangerates.org/) and cached in MySQL.

---

## Architecture

```
Browser/FE or internal services
        │
        ▼
 currency-service  (Rust / Axum)
  - GET /currencies         → list all currencies (public, auto-seeds if empty)
  - POST /currencies/sync   → force sync from API (auth required)
  - GET /rates?date=&from=&to= → get exchange rate (public, lazy-loads if missing)
        │
        ├──── MySQL (fintrack_currency schema) ──── DB cache
        │
        └──── openexchangerates.org API ─────────── on cache miss
```

**Rate computation**: openexchangerates.org always returns rates relative to USD. Cross-rates are computed as:
```
rate(A → B) = rates_usd[B] / rates_usd[A]
```

---

## REST API

### `GET /currencies`
Returns all currencies. Auto-seeds from openexchangerates.org if the table is empty.

### `POST /currencies/sync`
Forces a full re-sync of currency names from openexchangerates.org. Requires auth.

### `GET /rates?date=YYYY-MM-DD&from=USD&to=CAD`
Returns the exchange rate. Fetches from openexchangerates.org and caches in DB if not found.

**Response**
```json
{
  "success": true,
  "data": {
    "date": "2025-01-01",
    "from": "USD",
    "to": "CAD",
    "rate": 1.43
  }
}
```

### `GET /health`
Returns `{"status": "ok"}`.

---

## Configuration

| Variable                     | Default                                 | Description                         |
|------------------------------|-----------------------------------------|-------------------------------------|
| `DATABASE_URL`               | `mysql://user:password@localhost/fintrack_currency` | MySQL DSN         |
| `KEYCLOAK_REALM_URL`         | `http://keycloak:8080/realms/fintrack`  | Keycloak realm URL                  |
| `OPEN_EXCHANGE_RATES_APP_ID` | *(required)*                            | openexchangerates.org API key       |

---

## Development

```bash
cd currency-service
DATABASE_URL=mysql://user:password@localhost/fintrack_currency \
KEYCLOAK_REALM_URL=http://localhost:8081/realms/fintrack \
OPEN_EXCHANGE_RATES_APP_ID=your_app_id_here \
cargo run
```

### Run tests
```bash
cargo test
```

---

## Docker

```bash
# Production
docker build -t currency-service .

# Development (hot-reload)
docker build -f Dockerfile.dev -t currency-service:dev .
```

---

## Project structure

```
currency-service/
├── Cargo.toml
├── Dockerfile
├── Dockerfile.dev
├── clippy.toml
├── rustfmt.toml
├── migrations/
│   └── 0001_initial_schema.sql
├── src/
│   ├── main.rs
│   ├── app_state.rs
│   ├── db/
│   │   ├── mod.rs
│   │   └── connection.rs
│   ├── models/
│   │   ├── mod.rs
│   │   ├── currency.rs
│   │   └── exchange_rate.rs
│   ├── controllers/
│   │   ├── mod.rs
│   │   ├── currency_controller.rs
│   │   └── rate_controller.rs
│   ├── services/
│   │   ├── mod.rs
│   │   ├── currency_service.rs
│   │   └── rate_service.rs
│   ├── routes/
│   │   ├── mod.rs
│   │   └── currency_routes.rs
│   └── middleware/
│       ├── mod.rs
│       └── auth_middleware.rs
└── tests/
    └── integration_tests.rs
```
