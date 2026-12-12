
file_scope_array_compound_literal_address.x64:	file format elf64-x86-64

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
               	cmpb	$0x79, 0x1(%rax)
               	jne	<addr>
               	cmpb	$0x0, 0x3(%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x3, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x62, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x5, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x79, (%rax)
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x7a, 0x2(%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x69, 0x1(%rax)
               	jne	<addr>
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x62, 0x1(%rax)
               	jne	<addr>
               	cmpb	$0x0, 0x2(%rax)
               	jne	<addr>
               	cmpb	$0x0, 0x3(%rax)
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x63, 0x2(%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x68, 0x7(%rax)
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x7a, 0x2(%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x62, (%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x61, (%rax)
               	jne	<addr>
               	cmpb	$0x63, 0x1(%rax)
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x64, 0x1(%rax)
               	jne	<addr>
               	cmpb	$0x61, -0x4(%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	cmpb	$0x66, 0x7(%rax)
               	jne	<addr>
               	cmpb	$0x0, 0x9(%rax)
               	je	<addr>
               	movl	$0x6, %eax
               	retq
               	movq	<rip>, %rax # <addr>
               	cmpl	$0x62, 0x4(%rax)
               	jne	<addr>
               	cmpl	$0x0, 0x8(%rax)
               	jne	<addr>
               	movq	<rip>, %rax # <addr>
               	movq	(%rax), %rcx
               	cmpl	$0x62, (%rcx)
               	jne	<addr>
               	movq	-0x8(%rax), %rax
               	cmpl	$0x61, (%rax)
               	je	<addr>
               	movl	$0x7, %eax
               	retq
               	xorl	%eax, %eax
               	movl	$0x8, %ecx
               	cmpl	$0x4, <rip> # <addr>
               	cmovneq	%rcx, %rax
               	retq
