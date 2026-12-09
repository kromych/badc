
clock_monotonic_advances.aarch64:	file format elf64-littleaarch64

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
               	mov	x0, #-0x1               // =-1
               	str	x0, [sp, #0x8]
               	str	x0, [sp, #0x10]
               	mov	x0, #0x1                // =1
               	add	x1, sp, #0x8
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x8]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x10]
               	cmn	x0, #0x1
               	b.ne	<addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x8]
               	cmp	x0, #0x0
               	b.ge	<addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x10]
               	cmp	x0, #0x0
               	b.lt	<addr>
               	mov	x17, #0xca00            // =51712
               	movk	x17, #0x3b9a, lsl #16
               	cmp	x0, x17
               	b.lt	<addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	str	w0, [sp, #0x28]
               	mov	x1, #0x4240             // =16960
               	movk	x1, #0xf, lsl #16
               	ldrsw	x2, [sp, #0x28]
               	add	x2, x2, #0x1
               	str	w2, [sp, #0x28]
               	add	x0, x0, #0x1
               	cmp	w0, w1
               	b.lt	<addr>
               	mov	x0, #0x1                // =1
               	add	x1, sp, #0x18
               	bl	<addr>
               	sxtw	x0, w0
               	cbz	x0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	ldr	x0, [sp, #0x18]
               	ldr	x1, [sp, #0x8]
               	cmp	x0, x1
               	b.ge	<addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	cmp	x0, x1
               	b.ne	<addr>
               	ldr	x0, [sp, #0x20]
               	ldr	x1, [sp, #0x10]
               	cmp	x0, x1
               	b.ge	<addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
