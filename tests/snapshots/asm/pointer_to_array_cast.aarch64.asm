
pointer_to_array_cast.aarch64:	file format elf64-littleaarch64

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
               	mov	x0, #0x0                // =0
               	sub	x1, x29, #0x30
               	add	x2, x0, x0, lsl #1
               	strh	w2, [x1, x0, lsl #1]
               	add	x2, x0, #0x1
               	add	x3, x2, x2, lsl #1
               	strh	w3, [x1, x2, lsl #1]
               	add	x2, x0, #0x2
               	add	x3, x2, x2, lsl #1
               	strh	w3, [x1, x2, lsl #1]
               	add	x2, x0, #0x3
               	add	x3, x2, x2, lsl #1
               	strh	w3, [x1, x2, lsl #1]
               	add	x0, x0, #0x4
               	cmp	w0, #0x18
               	b.lt	<addr>
               	sub	x0, x29, #0x30
               	add	x1, x0, #0x10
               	sub	x0, x1, x0
               	cmp	x0, #0x10
               	b.eq	<addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldursh	x0, [x29, #-0x1c]
               	cmp	w0, #0x1e
               	b.eq	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldursh	x0, [x29, #-0x24]
               	cmp	w0, #0x12
               	b.eq	<addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
