
zero_test_of_memory.aarch64:	file format elf64-littleaarch64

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

<set_at16>:
               	ldrsh	x0, [x0, x1, lsl #1]
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<set_at64>:
               	ldr	x0, [x0, w1, sxtw #3]
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<read_then_clear>:
               	and	x2, x0, #0xff
               	mov	x0, #0x0                // =0
               	strb	w0, [x1]
               	cbz	x2, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x30
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x1, sp, #0x10
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, sp
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, sp
               	add	x0, x0, #0x6
               	mov	x1, #-0x1               // =-1
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, sp
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x10
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x10
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x10
               	add	x0, x0, #0x18
               	mov	x1, #-0x1               // =-1
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x10
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	strb	w0, [sp, #0x8]
               	add	x1, sp, #0x8
               	bl	<addr>
               	cbz	w0, <addr>
               	ldrb	w0, [sp, #0x8]
               	cbz	w0, <addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x1, sp, #0x8
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x30
               	ldp	x29, x30, [sp], #0x10
               	ret
