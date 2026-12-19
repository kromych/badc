
wide_string_pointer_array.x64:	file format elf64-x86-64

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
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x4c, (%rax)
               	jne	<addr>
               	cmpl	$0x42, 0x1c(%rax)
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x46, 0x1c(%rax)
               	jne	<addr>
               	cmpl	$0x6c, 0x20(%rax)
               	jne	<addr>
               	cmpl	$0x79, 0x30(%rax)
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x43, (%rax)
               	jne	<addr>
               	cmpl	$0x44, 0x4(%rax)
               	jne	<addr>
               	cmpl	$0x0, 0x8(%rax)
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movq	<rip>, %rdx # <addr>
               	movq	<rip>, %rcx # <addr>
               	cmpq	%rcx, %rdx
               	je	<addr>
               	cmpq	%rax, %rcx
               	jne	<addr>
               	movl	$0x4, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x61, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x63, 0x1(%rax)
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	cmpl	$0x61, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x62, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x63, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	cmpl	$0x78, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x79, <rip> # <addr>
               	jne	<addr>
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	cmpb	$0x68, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x69, <rip> # <addr>
               	jne	<addr>
               	cmpb	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x8, %eax
               	retq
               	xorl	%eax, %eax
               	retq
