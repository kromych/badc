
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

<set8>:
               	ldrsb	x0, [x0, #0x1]
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<clear8>:
               	ldrsb	x0, [x0, #0x1]
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<set16>:
               	ldrsh	x0, [x0, #0x6]
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<clear16>:
               	ldrsh	x0, [x0, #0x6]
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<set32>:
               	ldrsw	x0, [x0, #0x10]
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<clear32>:
               	ldrsw	x0, [x0, #0x10]
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<set64>:
               	ldr	x0, [x0, #0x28]
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<clear64>:
               	ldr	x0, [x0, #0x28]
               	cbnz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<setu8>:
               	ldrb	w0, [x0]
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<setu16>:
               	ldrh	w0, [x0]
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

<setu32>:
               	ldr	w0, [x0]
               	cbz	x0, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	mov	x0, #0x0                // =0
               	ret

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
               	ldrb	w2, [x0]
               	mov	x0, #0x0                // =0
               	strb	w0, [x1]
               	cbz	x2, <addr>
               	mov	x0, #0x1                // =1
               	ret
               	ret

<main>:
               	stp	x29, x30, [sp, #-0x10]!
               	mov	x29, sp
               	sub	sp, sp, #0x80
               	add	x0, sp, #0x48
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldp	x16, x17, [x1]
               	stp	x16, x17, [x0]
               	ldp	x16, x17, [x1, #0x10]
               	stp	x16, x17, [x0, #0x10]
               	ldp	x16, x17, [x1, #0x20]
               	stp	x16, x17, [x0, #0x20]
               	ldr	x16, [x1, #0x30]
               	str	x16, [x0, #0x30]
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x1                // =1
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x2                // =2
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #-0x80              // =-128
               	strb	w0, [sp, #0x49]
               	mov	x0, #-0x8000            // =-32768
               	strh	w0, [sp, #0x4e]
               	mov	x0, #-0x80000000        // =-2147483648
               	str	w0, [sp, #0x58]
               	mov	x0, #-0x8000000000000000 // =-9223372036854775808
               	str	x0, [sp, #0x70]
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x3                // =3
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x4                // =4
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x100              // =256
               	strh	w0, [sp, #0x4e]
               	mov	x0, #0x10000            // =65536
               	str	w0, [sp, #0x58]
               	mov	x0, #0x100000000        // =4294967296
               	str	x0, [sp, #0x70]
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x48
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x5                // =5
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, sp
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldrh	w16, [x1]
               	strh	w16, [x0]
               	add	x1, sp, #0x8
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	w16, [x2]
               	str	w16, [x1]
               	add	x1, sp, #0x10
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldr	x16, [x2]
               	str	x16, [x1]
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, sp
               	add	x0, x0, #0x1
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x8
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x8
               	add	x0, x0, #0x2
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x6                // =6
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x10
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x10
               	add	x0, x0, #0x4
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0x7                // =7
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x18
               	adrp	x1, <page>
               	add	x1, x1, <lo12>
               	ldr	x16, [x1]
               	str	x16, [x0]
               	add	x1, sp, #0x28
               	adrp	x2, <page>
               	add	x2, x2, <lo12>
               	ldp	x16, x17, [x2]
               	stp	x16, x17, [x1]
               	ldp	x16, x17, [x2, #0x10]
               	stp	x16, x17, [x1, #0x10]
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x18
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x18
               	add	x0, x0, #0x6
               	mov	x1, #-0x1               // =-1
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x18
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x8                // =8
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x28
               	mov	x1, #0x0                // =0
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x28
               	mov	x1, #0x1                // =1
               	bl	<addr>
               	cbz	w0, <addr>
               	add	x0, sp, #0x28
               	add	x0, x0, #0x18
               	mov	x1, #-0x1               // =-1
               	bl	<addr>
               	cbnz	w0, <addr>
               	add	x0, sp, #0x28
               	mov	x1, #0x3                // =3
               	bl	<addr>
               	cbnz	w0, <addr>
               	mov	x0, #0x9                // =9
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x5                // =5
               	strb	w0, [sp, #0x20]
               	add	x0, sp, #0x20
               	add	x1, sp, #0x20
               	bl	<addr>
               	cbz	w0, <addr>
               	ldrb	w0, [sp, #0x20]
               	cbz	w0, <addr>
               	mov	x0, #0xb                // =11
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	add	x0, sp, #0x20
               	add	x1, sp, #0x20
               	bl	<addr>
               	cbz	w0, <addr>
               	mov	x0, #0xc                // =12
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
               	mov	x0, #0x0                // =0
               	add	sp, sp, #0x80
               	ldp	x29, x30, [sp], #0x10
               	ret
