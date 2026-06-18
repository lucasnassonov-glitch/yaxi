use std::time::{Duration, SystemTime, UNIX_EPOCH};
use base64::Engine;
use base64::prelude::BASE64_STANDARD;
use serde_json::json;

const HMAC_KEY: &str = "pe/g9iHZkXcyI74L/VJkD33VJ736xsddtUvSjCNHP6AZ2/ztIpWY7SsCoxnKde5RfhFfCXuJWPUvPhumO0dpAw==";
const CONNECTION_ID: &str = "connection-96386142-60e5-4ca9-abcf-944efce5bc1e";
const KEY_ID: &str = "api-key-integration-a8bb74f9-50d7-49ac-8131-757898ede2ff";
const SCA: &str = "confirmation";
use routex_client::prelude::*;
use serde::Serialize;
use tokio::net::windows::named_pipe::PipeEnd::Client;
use uuid::Uuid;

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error>> {
    let credentials = Credentials {
        connection_id: CONNECTION_ID.parse().expect("not a string"),
        connection_data: None,
        user_id: Some(SCA.to_string()),
        password: None
    };


    fn issue_ticket<T>(
        ticket_id: &str,
        service: &str,
        data: T,
    ) -> Result<String, jsonwebtoken::errors::Error>
    where
        T: Serialize,
    {
        let header = jsonwebtoken::Header {
            alg: jsonwebtoken::Algorithm::HS256,
            kid: Some(KEY_ID.to_string()),
            ..Default::default()
        };

        jsonwebtoken::encode(
            &header,
            &json!({
            "data": {
                "service": service,
                "id": ticket_id,
                "data": data,
            },
            "exp": SystemTime::now()
                       .duration_since(UNIX_EPOCH)
                       .expect("Time went backwards")
                       .as_secs()
                       + 600,
        }),
            &jsonwebtoken::EncodingKey::from_secret(&BASE64_STANDARD.decode(HMAC_KEY)?),
        )
    }
    let ticket_id = Uuid::new_v4().to_string();
    let ticket_idb = Uuid::new_v4().to_string();

    let ticket: Authenticated<Ticket<AccountsService>> = issue_ticket(&ticket_id,"Accounts",())?.parse()?;
    let ticketb:Authenticated<Ticket<BalancesService>>= issue_ticket(&ticket_idb,"Balances",())?.parse()?;

    let client = RoutexClient::with_url("https://integration.yaxi.tech/".parse()?);

    let mut response = client.accounts(credentials.clone(), &ticket, [
        AccountField::Iban,
        AccountField::Bic,
        AccountField::Name,
        AccountField::DisplayName,
        AccountField::OwnerName,
        AccountField::Currency,
    ], None, ).send().await?;




    for _ in 0..30{
        match response {
            OBResponse::Result(result, _session, _connectiondata) => {
                let resultdata = result.to_data();
                println!("result: {:?}", resultdata);
                let iban= resultdata.data.first().unwrap().iban.clone().ok_or("")?;
                let mut responseb = client.balances(
                    credentials,
                    &ticketb,
                    [
                        AccountReference {
                            id: AccountIdentifier::Iban(iban),
                            currency: Some("EUR".to_string()),
                        }
                    ]
                ).send().await?;

               
                 return Ok(());


            }
            OBResponse::Dialog(Dialog{input:DialogInput::Confirmation {
                context,
                polling_delay_secs,
            },.. })=>{
                if let Some(sek) = polling_delay_secs{
                  tokio::time::sleep(Duration::from_secs(sek.into())).await;
                }
                response = client.confirm_accounts(&ticket, context).await?;
            }

            other => {
                return Err(format!("unexpected interrupt: {other:?}").into());

            }

        }

    }
    Err("kein Ergebnis nach 30 Versuchen".into())



    }
