use axum::http::{Request, StatusCode};
use axum::middleware::Next;
use axum::response::Response;
use validator::Validate;

// TODO: Adding connection to a database (e.g., SQLite, PostgreSQL) to persist manga data instead of using in-memory storage.

#[derive(Clone, serde::Serialize, serde::Deserialize)]
struct Manga {
    id: u32,
    title: String,
    authors: Vec<String>,
    chapters: u32,
    state_of_publishing: String,
}

fn validate_state(state: &str) -> Result<(), validator::ValidationError> {
    let valid_states = ["On Going", "Completed", "Hiatus", "Coming Soon"];
    if valid_states.contains(&state) {
        Ok(())
    } else {
        Err(validator::ValidationError::new("state_of_publishing"))
    }
}

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, Validate)]
struct CreateManga {
    #[validate(length(min = 1, message = "Title cannot be empty"))]
    title: String,
    #[validate(length(min = 1, message = "At least one author is required"))]
    authors: Vec<String>,
    #[validate(range(min = 0, message = "There must be at least 0 chapters"))]
    chapters: u32,
    #[validate(custom(function = "validate_state", message = "State of publishing must be 'On Going', 'Completed', 'Coming Soon', or 'Hiatus'"))]
    state_of_publishing: String,
}


#[derive(Clone, serde::Deserialize, Debug)]
struct FilterManga {
    page: Option<u32>,
    per_page: Option<u32>,
    limit: Option<u32>,
    state_of_publishing: Option<String>,
}

type AppState = std::sync::Arc<tokio::sync::Mutex<Vec<Manga>>>;

async fn get_all_mangas(axum::extract::State(state): axum::extract::State<AppState>, axum::extract::Query(filters): axum::extract::Query<FilterManga>) -> axum::Json<Vec<Manga>> {
    println!("[{}] : Received request to get all mangas with filters: {:?}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), filters);
    let mangas = state.lock().await;
    
    let mut filtered: Vec<Manga> = mangas.iter().cloned().collect();
    
    if let Some(state_filter) = filters.state_of_publishing {
        filtered.retain(|m| m.state_of_publishing == state_filter);
    }
    
    let per_page = filters.per_page.unwrap_or(10);
    let page = filters.page.unwrap_or(1);
    let skip_count = (page - 1) * per_page;
    
    let result: Vec<Manga> = filtered
        .into_iter()
        .skip(skip_count as usize)
        .take(per_page as usize)
        .collect();
    
    axum::Json(result)
}

async fn create_manga(
    axum::extract::State(state): axum::extract::State<AppState>,
    axum::extract::Json(payload): axum::extract::Json<CreateManga>,
) -> axum::Json<Manga> {
    println!("[{}] : Received request to create manga: {:?}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), payload);
    if let Err(_) = payload.validate() {
        return axum::Json(Manga {
            id: 0,
            title: String::new(),
            authors: vec![],
            chapters: 0,
            state_of_publishing: String::new(),
        });
    }
    let mut mangas = state.lock().await;
    let new_id = (mangas.len() as u32) + 1;
    let new_manga = Manga {
        id: new_id,
        title: payload.title,
        authors: payload.authors,
        chapters: payload.chapters,
        state_of_publishing: payload.state_of_publishing,
    };
    mangas.push(new_manga.clone());
    axum::Json(new_manga)
}

async fn auth_middleware<B>(
    req: Request<B>,
    next: Next,
) -> Result<Response, StatusCode> where
    B: Send + 'static,
{
    let headers = req.headers();
    
    // Vérifier la présence du header Authorization
    match headers.get("Authorization") {
        Some(auth_header) => {
            match auth_header.to_str() {
                Ok(auth_value) => {
                    // Vérifier le format "Bearer <token>"
                    if auth_value.starts_with("Bearer ") {
                        let token = &auth_value[7..];
                        
                        // Vérifier que le token n'est pas vide
                        if !token.is_empty() {
                            if token != "mysecrettoken" {
                                println!("[{}] : Unauthorized access attempt with token: {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), token);
                                return Err(StatusCode::UNAUTHORIZED);
                            } else {
                                println!("[{}] : Authorized access with valid token", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
                                let req = req.map(|_| axum::body::Body::empty());
                                Ok(next.run(req).await)
                            }
                        } else {
                            println!("[{}] : Unauthorized access attempt with empty token", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
                            Err(StatusCode::UNAUTHORIZED)
                        }
                    } else {
                        println!("[{}] : Unauthorized access attempt with invalid auth header: {}", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"), auth_value);
                        Err(StatusCode::UNAUTHORIZED)
                    }
                }
                Err(_) => {
                    println!("[{}] : Unauthorized access attempt with non-string auth header", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
                    Err(StatusCode::UNAUTHORIZED)
                },
            }
        }
        None => {
            println!("[{}] : Unauthorized access attempt with missing Authorization header", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
            Err(StatusCode::UNAUTHORIZED)
        },
    }
}

#[tokio::main]
async fn main() {
    println!("[{}] Initializing the manga server...", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));
    let app_state = AppState::new(tokio::sync::Mutex::new(vec![
        Manga {
            id: 1,
            title: "Attack on Titan".to_string(),
            authors: vec!["Hajime Isayama".to_string()],
            chapters: 139,
            state_of_publishing: "Completed".to_string(),
        },
        Manga {
            id: 2,
            title: "Demon Slayer".to_string(),
            authors: vec!["Koyoharu Gotouge".to_string()],
            chapters: 205,
            state_of_publishing: "Completed".to_string(),
        },
        Manga {
            id: 3,
            title: "Jujutsu Kaisen".to_string(),
            authors: vec!["Gege Akutami".to_string()],
            chapters: 264,
            state_of_publishing: "Ongoing".to_string(),
        },
        Manga {
            id: 4,
            title: "One Piece".to_string(),
            authors: vec!["Eiichiro Oda".to_string()],
            chapters: 1050,
            state_of_publishing: "Ongoing".to_string(),
        },
        Manga {
            id: 5,
            title: "My Hero Academia".to_string(),
            authors: vec!["Kohei Horikoshi".to_string()],
            chapters: 328,
            state_of_publishing: "Ongoing".to_string(),
        },
        Manga {
            id: 7,
            title: "My Dress-Up Darling".to_string(),
            authors: vec!["Shinichi Fukuda".to_string()],
            chapters: 100,
            state_of_publishing: "Ongoing".to_string(),
        },
        Manga {
            id: 8,
            title: "No Game No Life".to_string(),
            authors: vec!["Yuu Kamiya".to_string()],
            chapters: 20,
            state_of_publishing: "Completed".to_string(),
        },
        Manga {
            id: 9,
            title: "Rascal Does Not Dream of Bunny Girl Senpai".to_string(),
            authors: vec!["Hajime Kamoshida".to_string()],
            chapters: 30,
            state_of_publishing: "Completed".to_string(),
        }
    ]));

    let listener = tokio::net::TcpListener::bind("127.0.0.1:3000").await.unwrap();

    let app = axum::Router::new()
        .route("/mangas", axum::routing::get(get_all_mangas).post(create_manga))
        .route_layer(axum::middleware::from_fn(auth_middleware))
        .with_state(app_state);

    println!("[{}] Server is running on http://127.0.0.1:3000", chrono::Local::now().format("%Y-%m-%d %H:%M:%S"));

    axum::serve(listener, app).await.unwrap();
}