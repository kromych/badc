
const_bit_field_read.x64:	file format elf64-x86-64

Disassembly of section .text:

<_start>:
               	xorl	%ebp, %ebp
               	movq	%rsp, %rdi
               	movl	$<entry_off>, %esi
               	callq	<addr>
               	ud2
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3
               	int3

<main>:
               	cmpl	$-0x3, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x64, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x1, <rip> # <addr>
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movabsq	$0xabcdef0123, %r11     # imm = 0xABCDEF0123
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpl	$0xabc, <rip> # imm = 0xABC
                                                # <addr>
               	jne	<addr>
               	cmpl	$-0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpq	$0x65, <rip> # <addr>
               	jne	<addr>
               	cmpl	$-0x6, <rip> # <addr>
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	movabsq	$-0x123456789abcdef, %r11 # imm = 0xFEDCBA9876543211
               	cmpq	%r11, %rax
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	xorl	%eax, %eax
               	retq
