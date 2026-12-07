
typeof_row_bounds.aarch64:	file format elf64-littleaarch64

Disassembly of section .text:

<_start>:
               	mov	x29, #0x0               // =0
               	mov	x0, sp
               	mov	x1, <entry_off>
               	movk	x1, #0x0, lsl #16
               	b	<addr>
               	brk	#0x1
               	brk	#0x1
               	brk	#0x1

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	mov	x0, #0x100000000        // =4294967296
               	stur	x0, [x29, #-0x30]
               	mov	x0, #0x2                // =2
               	movk	x0, #0x3, lsl #32
               	stur	x0, [x29, #-0x28]
               	mov	x0, #0xa                // =10
               	movk	x0, #0xb, lsl #32
               	stur	x0, [x29, #-0x20]
               	mov	x0, #0xc                // =12
               	movk	x0, #0xd, lsl #32
               	stur	x0, [x29, #-0x18]
               	mov	x0, #0x14               // =20
               	movk	x0, #0x15, lsl #32
               	stur	x0, [x29, #-0x10]
               	mov	x0, #0x16               // =22
               	movk	x0, #0x17, lsl #32
               	stur	x0, [x29, #-0x8]
               	sub	x0, x29, #0x30
               	add	x1, x0, #0x10
               	sub	x0, x1, x0
               	asr	x1, x0, #63
               	add	x0, x0, x1, lsr #62
               	asr	x0, x0, #2
               	cmp	x0, #0x4
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
