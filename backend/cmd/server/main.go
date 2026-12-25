package main

import (
	"context"
	"errors"
	"log"
	"net/http"
	"os/signal"
	"syscall"
	"time"

	"github.com/tsumawari/kumo/backend/internal/config"
	"github.com/tsumawari/kumo/backend/internal/db"
	"github.com/tsumawari/kumo/backend/internal/httpapi"
	"github.com/tsumawari/kumo/backend/internal/store"
	"github.com/tsumawari/kumo/backend/internal/tasklist"
	"github.com/tsumawari/kumo/backend/internal/ws"
)

func main() {
	cfg := config.Load()

	ctx, stop := signal.NotifyContext(context.Background(), syscall.SIGINT, syscall.SIGTERM)
	defer stop()

	pool, err := db.Connect(ctx, cfg.DatabaseURL)
	if err != nil {
		log.Fatalf("database connection failed: %v", err)
	}
	defer pool.Close()

	if err := db.Migrate(ctx, pool); err != nil {
		log.Fatalf("database migration failed: %v", err)
	}

	pgStore := store.NewPostgresStore(pool)
	listsMgr := tasklist.NewManager(pgStore, nil)
	wsHub := ws.NewHub()

	tasklist.StartHourlyRecalculation(ctx, pgStore.ListUsers, listsMgr, wsHub.BroadcastTopTasks)

	srv := &http.Server{
		Addr:              ":" + cfg.Port,
		Handler:           httpapi.NewRouterWithDeps(pgStore, listsMgr, wsHub),
		ReadHeaderTimeout: 5 * time.Second,
	}

	go func() {
		log.Printf("kumo backend listening on :%s", cfg.Port)
		if err := srv.ListenAndServe(); err != nil && !errors.Is(err, http.ErrServerClosed) {
			log.Fatalf("server error: %v", err)
		}
	}()

	<-ctx.Done()
	shutdownCtx, cancel := context.WithTimeout(context.Background(), 10*time.Second)
	defer cancel()
	if err := srv.Shutdown(shutdownCtx); err != nil {
		log.Printf("graceful shutdown error: %v", err)
	}
}
