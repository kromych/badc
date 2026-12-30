
clang_os_log_format_builtins.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	add	x2, x0, #0x0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x20
               	mov	x3, #0x99               // =153
               	mov	x1, #0x1234             // =4660
               	mov	x5, #0x708              // =1800
               	movk	x5, #0x506, lsl #16
               	movk	x5, #0x304, lsl #32
               	movk	x5, #0x102, lsl #48
               	mov	x7, #0x0                // =0
               	mov	x8, #0x1                // =1
               	mov	x0, #0x4                // =4
               	mov	x2, #0x100              // =256
               	movk	x2, #0x400, lsl #16
               	movk	x2, #0x3344, lsl #32
               	movk	x2, #0x1122, lsl #48
               	str	x2, [sp, #0x18]
               	ldr	x2, [sp, #0x18]
               	mov	x17, #0x100             // =256
               	movk	x17, #0x400, lsl #16
               	movk	x17, #0x3344, lsl #32
               	movk	x17, #0x1122, lsl #48
               	cmp	x2, x17
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, #-0xff00            // =-65280
               	movk	x2, #0x400, lsl #16
               	movk	x2, #0xfffe, lsl #32
               	str	x2, [sp, #0x18]
               	ldr	x2, [sp, #0x18]
               	mov	x17, #-0xff00           // =-65280
               	movk	x17, #0x400, lsl #16
               	movk	x17, #0xfffe, lsl #32
               	cmp	x2, x17
               	b.eq	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, #0x100              // =256
               	movk	x2, #0x800, lsl #16
               	movk	x2, #0xeeee, lsl #32
               	movk	x2, #0xeeee, lsl #48
               	mov	x6, #0x8                // =8
               	str	x2, [sp, #0x10]
               	mov	x2, #0x4000000000000000 // =4611686018427387904
               	stur	x2, [sp, #0x14]
               	ldr	x2, [sp, #0x10]
               	mov	x17, #0x100             // =256
               	movk	x17, #0x800, lsl #16
               	eor	x2, x2, x17
               	ldr	w4, [sp, #0x18]
               	eor	x4, x4, #0x40000000
               	orr	x2, x2, x4
               	cbz	x2, <addr>
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, #0x100              // =256
               	movk	x2, #0x800, lsl #16
               	movk	x2, #0xeeee, lsl #32
               	movk	x2, #0xeeee, lsl #48
               	str	x2, [sp, #0x10]
               	stur	x5, [sp, #0x14]
               	ldr	x2, [sp, #0x10]
               	mov	x17, #0x100             // =256
               	movk	x17, #0x800, lsl #16
               	movk	x17, #0x708, lsl #32
               	movk	x17, #0x506, lsl #48
               	eor	x2, x2, x17
               	ldr	w4, [sp, #0x18]
               	mov	x17, #0x304             // =772
               	movk	x17, #0x102, lsl #16
               	eor	x4, x4, x17
               	orr	x2, x2, x4
               	cbz	x2, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, #-0x1111111111111112 // =-1229782938247303442
               	str	x2, [sp, #0x10]
               	mov	x2, #0x102              // =258
               	movk	x2, #0x820, lsl #16
               	str	w2, [sp, #0x10]
               	stur	x1, [sp, #0x14]
               	ldr	x2, [sp, #0x10]
               	mov	x17, #0x102             // =258
               	movk	x17, #0x820, lsl #16
               	movk	x17, #0x1234, lsl #32
               	eor	x2, x2, x17
               	ldr	w4, [sp, #0x18]
               	orr	x2, x2, x4
               	cbz	x2, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, #-0x1111111111111112 // =-1229782938247303442
               	str	x2, [sp, #0x10]
               	mov	x2, #0x102              // =258
               	movk	x2, #0x822, lsl #16
               	str	w2, [sp, #0x10]
               	stur	x1, [sp, #0x14]
               	ldr	x2, [sp, #0x10]
               	mov	x17, #0x102             // =258
               	movk	x17, #0x822, lsl #16
               	movk	x17, #0x1234, lsl #32
               	eor	x2, x2, x17
               	ldr	w4, [sp, #0x18]
               	orr	x2, x2, x4
               	cbz	x2, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, #0x101              // =257
               	movk	x2, #0x401, lsl #16
               	movk	x2, #0x7, lsl #32
               	str	x2, [sp, #0x18]
               	ldr	x2, [sp, #0x18]
               	mov	x17, #0x101             // =257
               	movk	x17, #0x401, lsl #16
               	movk	x17, #0x7, lsl #32
               	cmp	x2, x17
               	b.eq	<addr>
               	mov	x0, x6
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, #-0x1111111111111112 // =-1229782938247303442
               	str	x2, [sp, #0x10]
               	mov	x2, #0x103              // =259
               	movk	x2, #0x825, lsl #16
               	str	w2, [sp, #0x10]
               	stur	x1, [sp, #0x14]
               	ldr	x2, [sp, #0x10]
               	mov	x17, #0x103             // =259
               	movk	x17, #0x825, lsl #16
               	movk	x17, #0x1234, lsl #32
               	eor	x2, x2, x17
               	ldr	w4, [sp, #0x18]
               	orr	x2, x2, x4
               	cbz	x2, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1111111111111112 // =-1229782938247303442
               	str	x0, [sp, #0x10]
               	mov	x0, #0x10               // =16
               	mov	x2, #0x202              // =514
               	movk	x2, #0x410, lsl #16
               	movk	x2, #0x5, lsl #32
               	str	x2, [sp, #0x8]
               	mov	x2, #0x820              // =2080
               	strh	w2, [sp, #0x10]
               	stur	x1, [sp, #0x12]
               	ldr	x2, [sp, #0x8]
               	mov	x17, #0x202             // =514
               	movk	x17, #0x410, lsl #16
               	movk	x17, #0x5, lsl #32
               	eor	x2, x2, x17
               	ldr	x4, [sp, #0x10]
               	mov	x17, #0x820             // =2080
               	movk	x17, #0x1234, lsl #16
               	eor	x4, x4, x17
               	orr	x2, x2, x4
               	ldrh	w4, [sp, #0x18]
               	orr	x2, x2, x4
               	cbz	x2, <addr>
               	mov	x0, #0xa                // =10
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x2, #-0x1111111111111112 // =-1229782938247303442
               	str	x2, [sp, #0x10]
               	mov	x2, #0x11               // =17
               	mov	x4, #0x203              // =515
               	movk	x4, #0x411, lsl #16
               	movk	x4, #0x10, lsl #32
               	str	x4, [sp, #0x8]
               	mov	x4, #0x821              // =2081
               	strh	w4, [sp, #0x10]
               	stur	x1, [sp, #0x12]
               	ldr	x1, [sp, #0x8]
               	mov	x17, #0x203             // =515
               	movk	x17, #0x411, lsl #16
               	movk	x17, #0x10, lsl #32
               	eor	x1, x1, x17
               	ldr	x4, [sp, #0x10]
               	mov	x17, #0x821             // =2081
               	movk	x17, #0x1234, lsl #16
               	eor	x4, x4, x17
               	orr	x1, x1, x4
               	ldrh	w4, [sp, #0x18]
               	orr	x1, x1, x4
               	cbz	x1, <addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #-0x1111111111111112 // =-1229782938247303442
               	str	x1, [sp, #0x10]
               	mov	x1, #0x202              // =514
               	movk	x1, #0x410, lsl #16
               	movk	x1, #0x3, lsl #32
               	str	x1, [sp, #0x8]
               	mov	x1, #0x830              // =2096
               	strh	w1, [sp, #0x10]
               	stur	x3, [sp, #0x12]
               	ldr	x1, [sp, #0x8]
               	mov	x17, #0x202             // =514
               	movk	x17, #0x410, lsl #16
               	movk	x17, #0x3, lsl #32
               	eor	x1, x1, x17
               	ldr	x4, [sp, #0x10]
               	mov	x17, #0x830             // =2096
               	movk	x17, #0x99, lsl #16
               	eor	x4, x4, x17
               	orr	x1, x1, x4
               	ldrh	w4, [sp, #0x18]
               	orr	x1, x1, x4
               	cbz	x1, <addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #-0x1111111111111112 // =-1229782938247303442
               	str	x1, [sp, #0x10]
               	mov	x1, #0x202              // =514
               	movk	x1, #0x870, lsl #16
               	movk	x1, #0x6261, lsl #32
               	str	x1, [sp, #0x8]
               	str	wzr, [sp, #0x10]
               	mov	x1, #0x402              // =1026
               	strh	w1, [sp, #0x14]
               	stur	w8, [sp, #0x16]
               	ldr	x1, [sp, #0x8]
               	mov	x17, #0x202             // =514
               	movk	x17, #0x870, lsl #16
               	movk	x17, #0x6261, lsl #32
               	eor	x1, x1, x17
               	ldr	x4, [sp, #0x10]
               	mov	x17, #0x40200000000     // =4406636445696
               	movk	x17, #0x1, lsl #48
               	eor	x4, x4, x17
               	orr	x1, x1, x4
               	ldrh	w4, [sp, #0x18]
               	orr	x1, x1, x4
               	cbz	x1, <addr>
               	mov	x0, #0xe                // =14
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0x301              // =769
               	movk	x1, #0x400, lsl #16
               	movk	x1, #0x4, lsl #32
               	str	x1, [sp, #0x8]
               	mov	x1, #0x400              // =1024
               	movk	x1, #0x5, lsl #16
               	movk	x1, #0x401, lsl #48
               	str	x1, [sp, #0x10]
               	mov	x1, #0x6                // =6
               	str	w1, [sp, #0x18]
               	ldr	x1, [sp, #0x8]
               	mov	x17, #0x301             // =769
               	movk	x17, #0x400, lsl #16
               	movk	x17, #0x4, lsl #32
               	eor	x1, x1, x17
               	ldr	x4, [sp, #0x10]
               	mov	x17, #0x400             // =1024
               	movk	x17, #0x5, lsl #16
               	movk	x17, #0x401, lsl #48
               	eor	x4, x4, x17
               	orr	x1, x1, x4
               	cbz	x1, <addr>
               	mov	x0, #0xf                // =15
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x1, #0xeeee             // =61166
               	movk	x1, #0xeeee, lsl #16
               	str	w1, [sp, #0x18]
               	mov	x1, #0x200              // =512
               	movk	x1, #0x400, lsl #16
               	movk	x1, #0x8, lsl #32
               	str	x1, [sp, #0x10]
               	mov	x1, #0x400              // =1024
               	mov	x4, #0x9                // =9
               	strh	w1, [sp, #0x18]
               	stur	w4, [sp, #0x1a]
               	ldr	x1, [sp, #0x10]
               	mov	x17, #0x200             // =512
               	movk	x17, #0x400, lsl #16
               	movk	x17, #0x8, lsl #32
               	eor	x1, x1, x17
               	ldur	x4, [sp, #0x16]
               	mov	x17, #0x4000000         // =67108864
               	movk	x17, #0x9, lsl #32
               	eor	x4, x4, x17
               	orr	x1, x1, x4
               	cbz	x1, <addr>
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x1111111111111112 // =-1229782938247303442
               	str	x0, [sp, #0x10]
               	mov	x0, #0x102              // =258
               	movk	x0, #0x830, lsl #16
               	str	w0, [sp, #0x10]
               	stur	x3, [sp, #0x14]
               	ldr	x0, [sp, #0x10]
               	mov	x17, #0x102             // =258
               	movk	x17, #0x830, lsl #16
               	movk	x17, #0x99, lsl #32
               	eor	x0, x0, x17
               	ldr	w1, [sp, #0x18]
               	orr	x0, x0, x1
               	cbz	x0, <addr>
               	mov	x0, x2
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x100              // =256
               	movk	x0, #0x400, lsl #16
               	movk	x0, #0x1, lsl #32
               	str	x0, [sp, #0x18]
               	ldr	x0, [sp, #0x18]
               	mov	x17, #0x100             // =256
               	movk	x17, #0x400, lsl #16
               	movk	x17, #0x1, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x12               // =18
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x100              // =256
               	movk	x0, #0x400, lsl #16
               	movk	x0, #0x1, lsl #32
               	str	x0, [sp, #0x18]
               	ldr	x0, [sp, #0x18]
               	mov	x17, #0x100             // =256
               	movk	x17, #0x400, lsl #16
               	movk	x17, #0x1, lsl #32
               	cmp	x0, x17
               	b.eq	<addr>
               	mov	x0, #0x13               // =19
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	adrp	x1, <page>
               	ldrsw	x0, [x1, #0x20]
               	add	x3, x0, #0x1
               	add	x2, x3, #0x1
               	str	w2, [x1, #0x20]
               	cmp	w2, #0x2
               	b.ne	<addr>
               	and	x0, x3, #0xff
               	cmp	w0, #0x1
               	b.ne	<addr>
               	and	x0, x2, #0xff
               	cmp	w0, #0x2
               	b.eq	<addr>
               	mov	x0, #0x14               // =20
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x1                // =1
               	str	w0, [x1, #0x20]
               	mov	x0, x7
               	add	sp, sp, #0x20
               	ldp	x29, x30, [sp], #0x10
               	ret
