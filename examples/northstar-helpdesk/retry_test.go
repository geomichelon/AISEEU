// SPDX-License-Identifier: Apache-2.0
package fixture

import (
	"context"
	"errors"
	"testing"
)

type fakeGenerator struct {
	calls int
	failures int
}

func (f *fakeGenerator) GenerateContent(context.Context) error {
	f.calls++
	if f.calls <= f.failures {
		return errors.New("synthetic error")
	}
	return nil
}

func TestRetryThenSuccess(t *testing.T) {
	f := &fakeGenerator{failures: 1}
	if err := Generate(context.Background(), f); err != nil || f.calls != 2 {
		t.Fatalf("expected retry then success; attempts=%d err=%v", f.calls, err)
	}
}

func TestRetryLimit(t *testing.T) {
	f := &fakeGenerator{failures: 3}
	if err := Generate(context.Background(), f); err == nil || f.calls != 3 {
		t.Fatalf("expected failure after three attempts; attempts=%d err=%v", f.calls, err)
	}
}
