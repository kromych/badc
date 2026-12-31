
struct_member_copy_from_global.aarch64:	file format elf64-littleaarch64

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

<new_client>:
               	adrp	x0, <page>
               	ldr	w1, [x0, #0x10]
               	mov	x2, #0x9                // =9
               	str	w2, [x0, #0x10]
               	cmn	w1, #0x1
               	mov	x16, #0x1               // =1
               	mov	x17, #-0x64             // =-100
               	csel	x0, x16, x17, ge
               	add	x0, x0, #0x1
               	add	x0, x0, #0x1
               	ret

<main>:
               	adrp	x0, <page>
               	ldr	w1, [x0, #0x10]
               	mov	x2, #0x9                // =9
               	str	w2, [x0, #0x10]
               	cmn	w1, #0x1
               	b.lt	<addr>
               	mov	x0, #0x0                // =0
               	ret
               	mov	x0, #0x2                // =2
               	ret
