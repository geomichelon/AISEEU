// SPDX-License-Identifier: Apache-2.0
// Synthetic fixture for syntax correlation; not an actual provider SDK.
package fixture

import (
    "context"
    "time"
)

type Generator interface {
    GenerateContent(context.Context) error
}

func Generate(ctx context.Context, client Generator) error {
    var err error
    for attempt := 0; attempt < 3; attempt++ {
        attemptCtx, cancel := context.WithTimeout(ctx, 2*time.Second)
        // aiseeu:callsite generate
        err = client.GenerateContent(attemptCtx)
        cancel()
        if err == nil {
            return nil
        }
    }
    return err
}
