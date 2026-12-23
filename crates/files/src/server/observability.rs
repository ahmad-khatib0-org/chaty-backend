use std::{process::exit, sync::Arc};

use actix_web::rt::spawn;
use chaty_config::Settings;
use chaty_result::errors::BoxedErr;
use chaty_utils::observability::Observability;
use opentelemetry::{
  KeyValue,
  metrics::{Counter, Histogram},
};

/// OpenTelemetry + Prometheus metrics collector for Files service
pub struct MetricsCollector {
  config: Arc<Settings>,
  obsrv: Arc<Observability>,
  // Counters
  pub files_upload_total: Counter<u64>,
  pub files_upload_failed: Counter<u64>,
  pub files_delete_total: Counter<u64>,
  pub files_delete_failed: Counter<u64>,
  pub db_operations_total: Counter<u64>,
  pub db_operations_failed: Counter<u64>,
  pub users_get_default_avatar_total: Counter<u64>,
  // Histograms
  pub request_duration_seconds: Histogram<f64>,
  pub db_operation_duration_seconds: Histogram<f64>,
  pub cache_operation_duration_seconds: Histogram<f64>,
}

impl Clone for MetricsCollector {
  fn clone(&self) -> Self {
    Self {
      config: self.config.clone(),
      obsrv: self.obsrv.clone(),
      files_upload_total: self.files_upload_total.clone(),
      files_upload_failed: self.files_upload_failed.clone(),
      files_delete_total: self.files_delete_total.clone(),
      files_delete_failed: self.files_delete_failed.clone(),
      db_operations_total: self.db_operations_total.clone(),
      db_operations_failed: self.db_operations_failed.clone(),
      users_get_default_avatar_total: self.users_get_default_avatar_total.clone(),
      request_duration_seconds: self.request_duration_seconds.clone(),
      db_operation_duration_seconds: self.db_operation_duration_seconds.clone(),
      cache_operation_duration_seconds: self.cache_operation_duration_seconds.clone(),
    }
  }
}

impl std::fmt::Debug for MetricsCollector {
  fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
    f.debug_struct("MetricsCollector").finish()
  }
}

pub struct MetricsCollectorArgs {
  pub config: Arc<Settings>,
}

impl MetricsCollector {
  pub async fn new(args: MetricsCollectorArgs) -> Result<Self, BoxedErr> {
    let obsrv = Arc::new(Observability::new("files.observability.new").await?);
    let meter = Arc::new(obsrv.meter.clone());

    let files_upload_total =
      meter.u64_counter("files_upload").with_description("Total file upload requests").build();

    let files_upload_failed = meter
      .u64_counter("files_upload_failed")
      .with_description("Total failed file upload requests")
      .build();

    let files_delete_total =
      meter.u64_counter("files_delete").with_description("Total file delete requests").build();

    let files_delete_failed = meter
      .u64_counter("files_delete_failed")
      .with_description("Total failed file delete requests")
      .build();

    // --- Database Metrics ---
    let db_operations_total = meter
      .u64_counter("files_db_operations")
      .with_description("Total database operations")
      .build();

    let db_operations_failed = meter
      .u64_counter("files_db_operations_failed")
      .with_description("Total failed database operations")
      .build();

    let users_get_default_avatar_total = meter
      .u64_counter("files_users_get_default_avatar_total")
      .with_description("Total users_get_default_avatar requests")
      .build();

    // --- Duration Histograms ---
    let request_duration_seconds = meter
      .f64_histogram("files_request_duration_seconds")
      .with_description("Request duration in seconds")
      .build();

    let db_operation_duration_seconds = meter
      .f64_histogram("files_db_operation_duration_seconds")
      .with_description("Database operation duration in seconds")
      .build();

    let cache_operation_duration_seconds = meter
      .f64_histogram("files_cache_operation_duration_seconds")
      .with_description("Cache operation duration in seconds")
      .build();

    // Start HTTP server to expose metrics for Prometheus
    let metrics_addr = args.config.hosts.files_metrics.clone();
    let obsrv_clone = obsrv.clone();
    spawn(async move {
      if let Err(err) = obsrv_clone.run(&metrics_addr, "files").await {
        println!("files.observability.run, metrics server error, {err}");
        exit(1);
      }
    });

    Ok(MetricsCollector {
      config: args.config,
      obsrv: Arc::clone(&obsrv),
      files_upload_total,
      files_upload_failed,
      files_delete_total,
      files_delete_failed,
      db_operations_total,
      db_operations_failed,
      users_get_default_avatar_total,
      request_duration_seconds,
      db_operation_duration_seconds,
      cache_operation_duration_seconds,
    })
  }

  pub fn record_files_upload_success(&self) {
    self.files_upload_total.add(1, &[]);
  }

  pub fn record_files_upload_failure(&self) {
    self.files_upload_total.add(1, &[]);
    self.files_upload_failed.add(1, &[]);
  }

  pub fn record_files_delete_success(&self) {
    self.files_delete_total.add(1, &[]);
  }

  pub fn record_files_delete_failure(&self) {
    self.files_delete_total.add(1, &[]);
    self.files_delete_failed.add(1, &[]);
  }

  pub fn record_db_operation(&self, operation: &str) {
    self.db_operations_total.add(1, &[KeyValue::new("operation", operation.to_string())]);
  }

  pub fn record_users_get_default_avatar_success(&self) {
    self.users_get_default_avatar_total.add(1, &[]);
  }

  pub fn record_db_error(&self, operation: &str, error: &str) {
    self.db_operations_failed.add(
      1,
      &[
        KeyValue::new("operation", operation.to_string()),
        KeyValue::new("error", error.to_string()),
      ],
    );
  }

  pub fn observe_request_duration(&self, endpoint: &str, duration_secs: f64) {
    self
      .request_duration_seconds
      .record(duration_secs, &[KeyValue::new("endpoint", endpoint.to_string())]);
  }

  pub fn observe_db_operation_duration(&self, operation: &str, duration_secs: f64) {
    self
      .db_operation_duration_seconds
      .record(duration_secs, &[KeyValue::new("operation", operation.to_string())]);
  }

  pub fn observe_cache_operation_duration(&self, operation: &str, duration_secs: f64) {
    self
      .cache_operation_duration_seconds
      .record(duration_secs, &[KeyValue::new("operation", operation.to_string())]);
  }
}
