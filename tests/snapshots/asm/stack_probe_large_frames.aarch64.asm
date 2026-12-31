
stack_probe_large_frames.aarch64:	file format elf64-littleaarch64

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

<by_value>:
               	ldr	x1, [x0]
               	ldr	x2, [x0, #0x2330]
               	add	x1, x1, x2
               	ldrb	w2, [x0, #0x8]
               	add	x1, x1, x2
               	mov	x17, #0x232f            // =9007
               	add	x0, x0, x17
               	ldrb	w0, [x0]
               	add	x0, x1, x0
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x1, lsl #12   // =0x1000
               	str	xzr, [sp]
               	sub	sp, sp, #0x670
               	mov	x1, sp
               	mov	x0, #0x4                // =4
               	str	x0, [sp]
               	mov	x0, #0x5                // =5
               	str	x0, [sp, #0x2330]
               	mov	x0, #0x6                // =6
               	strb	w0, [sp, #0x8]
               	mov	x17, #0x232f            // =9007
               	add	x0, x1, x17
               	mov	x2, #0x7                // =7
               	strb	w2, [x0]
               	add	x0, sp, #0x2, lsl #12   // =0x2000
               	add	x0, x0, #0x338
               	mov	x16, x0
               	mov	x17, #0x2330            // =9008
               	add	x17, x1, x17
               	ldp	x9, x10, [x1], #0x10
               	stp	x9, x10, [x16], #0x10
               	cmp	x1, x17
               	b.ne	<addr>
               	ldr	x9, [x1]
               	str	x9, [x16]
               	bl	<addr>
               	cmp	x0, #0x16
               	b.eq	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x4, lsl #12   // =0x4000
               	add	sp, sp, #0x670
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x2a               // =42
               	add	sp, sp, #0x4, lsl #12   // =0x4000
               	add	sp, sp, #0x670
               	ldp	x29, x30, [sp], #0x10
               	ret
