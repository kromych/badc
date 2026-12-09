
array_typedef_derivations.x64:	file format elf64-x86-64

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
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x6, %eax
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movl	<rip>, %ecx # <addr>
               	cmpl	$0x2, %ecx
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	cmpl	$0x6, %eax
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movl	<rip>, %ecx # <addr>
               	cmpl	$0x4, %ecx
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	movl	<rip>, %eax # <addr>
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpl	$0x4, %ecx
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movl	<rip>, %ecx # <addr>
               	cmpl	$0x6, %ecx
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	movl	<rip>, %edx # <addr>
               	cmpl	$0x3, %edx
               	je	<addr>
               	movl	$0x9, %eax
               	retq
               	movl	<rip>, %edx # <addr>
               	cmpl	$0x4, %edx
               	jne	<addr>
               	cmpl	$0x5, %eax
               	je	<addr>
               	movl	$0xb, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	movl	0x4(%rax), %edx
               	cmpl	$0x2, %edx
               	jne	<addr>
               	cmpl	$0x6, %ecx
               	je	<addr>
               	movl	$0xc, %eax
               	retq
               	movl	0x8(%rax), %eax
               	cmpl	$0x3, %eax
               	je	<addr>
               	movl	$0xd, %eax
               	retq
               	xorl	%eax, %eax
               	retq
               	movl	$0xa, %eax
               	retq
