
page_multiple_alignment.x64:	file format elf64-x86-64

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
               	leaq	<rip>, %rax # <addr>
               	testl	$0x3fff, %eax           # imm = 0x3FFF
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	testl	$0x3fff, %ecx           # imm = 0x3FFF
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	testl	$0x3fff, %ecx           # imm = 0x3FFF
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	testl	$0x3fff, %ecx           # imm = 0x3FFF
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	testl	$0x3fff, %ecx           # imm = 0x3FFF
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	addl	$0x4000, %ecx           # imm = 0x4000
               	testl	$0x3fff, %ecx           # imm = 0x3FFF
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	leaq	<rip>, %rcx # <addr>
               	leal	0x8000(%rcx), %edx
               	testl	$0x3fff, %edx           # imm = 0x3FFF
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	leal	0xc000(%rcx), %edx
               	testl	$0x3fff, %edx           # imm = 0x3FFF
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	addl	$0x10000, %ecx          # imm = 0x10000
               	testl	$0x3fff, %ecx           # imm = 0x3FFF
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	leal	0x1(%rax), %ecx
               	testl	$0x3fff, %ecx           # imm = 0x3FFF
               	jne	<addr>
               	movl	$0x14, %eax
               	retq
               	addl	$0x2000, %eax           # imm = 0x2000
               	testl	$0x3fff, %eax           # imm = 0x3FFF
               	jne	<addr>
               	movl	$0x15, %eax
               	retq
               	movl	$0xb, <rip> # <addr>
               	movl	$0x16, <rip> # <addr>
               	movl	$0x21, <rip> # <addr>
               	movl	$0x2c, <rip> # <addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0xb, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x16, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x21, %eax
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x2c, %eax
               	je	<addr>
               	movl	$0x1e, %eax
               	retq
               	xorl	%eax, %eax
               	retq
