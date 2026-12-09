
zero_fill_narrow_member_guard.x64:	file format elf64-x86-64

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
               	movl	$0x2, %eax
               	movl	%eax, <rip> # <addr>
               	movl	$0x7, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movl	%ecx, <rip> # <addr>
               	movl	<rip>, %esi # <addr>
               	movq	%rcx, %rdx
               	testl	%eax, %eax
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	<rip>, %edx # <addr>
               	nopw	(%rax,%rax)
               	cmpl	$0x2, %eax
               	jb	<addr>
               	movl	<rip>, %eax # <addr>
               	testb	$0x1, %al
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	%esi, %eax
               	jne	<addr>
               	xorl	%eax, %eax
               	nopl	(%rax,%rax)
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rcx, %rax
               	cmpl	$0x7, %edx
               	je	<addr>
               	movl	$0x1, %eax
               	retq
               	cmpl	$0x1, <rip> # <addr>
               	je	<addr>
               	movl	$0x2, %eax
               	retq
               	movl	$0x3, <rip> # <addr>
               	movl	$0x9, <rip> # <addr>
               	xorl	%ecx, %ecx
               	movl	%ecx, <rip> # <addr>
               	movl	$0x2, %eax
               	movl	<rip>, %esi # <addr>
               	movq	%rcx, %rdx
               	testl	%eax, %eax
               	je	<addr>
               	addl	$0x1, <rip> # <addr>
               	movl	<rip>, %edx # <addr>
               	cmpl	$0x2, %eax
               	jb	<addr>
               	movl	<rip>, %eax # <addr>
               	testb	$0x1, %al
               	jne	<addr>
               	movl	<rip>, %eax # <addr>
               	cmpl	%esi, %eax
               	jne	<addr>
               	movq	%rcx, %rax
               	nopl	(%rax)
               	jmp	<addr>
               	movl	$0x1, %eax
               	jmp	<addr>
               	movq	%rcx, %rax
               	cmpl	$0x9, %edx
               	je	<addr>
               	movl	$0x3, %eax
               	retq
               	cmpl	$0x2, <rip> # <addr>
               	je	<addr>
               	movl	$0x4, %eax
               	retq
               	cmpl	$0x0, <rip> # <addr>
               	je	<addr>
               	movl	$0x5, %eax
               	retq
               	xorl	%eax, %eax
               	retq
