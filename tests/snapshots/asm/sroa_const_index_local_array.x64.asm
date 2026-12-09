
sroa_const_index_local_array.x64:	file format elf64-x86-64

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

<rounds>:
               	pushq	%rbx
               	movq	(%rdi), %rax
               	movq	0x8(%rdi), %rcx
               	movq	0x10(%rdi), %rdx
               	movq	0x18(%rdi), %r8
               	movq	0x20(%rdi), %r9
               	movq	0x28(%rdi), %r10
               	movq	0x30(%rdi), %r11
               	movq	0x38(%rdi), %rdi
               	leal	-0x1(%rsi), %ebx
               	testl	%esi, %esi
               	jle	<addr>
               	movq	%rdi, %rsi
               	shlq	%rsi
               	addq	%r11, %rsi
               	shlq	%r11
               	addq	%r10, %r11
               	shlq	%r10
               	addq	%r9, %r10
               	shlq	%r9
               	addq	%r8, %r9
               	shlq	%r8
               	addq	%rdx, %r8
               	shlq	%rdx
               	addq	%rcx, %rdx
               	shlq	%rcx
               	addq	%rax, %rcx
               	shlq	%rax
               	xorq	%rdi, %rax
               	movq	%rsi, %rdi
               	movq	%rbx, %rsi
               	leal	-0x1(%rsi), %ebx
               	testl	%esi, %esi
               	jg	<addr>
               	addq	%rcx, %rax
               	addq	%rdx, %rax
               	addq	%r8, %rax
               	addq	%r9, %rax
               	addq	%r10, %rax
               	addq	%r11, %rax
               	addq	%rdi, %rax
               	popq	%rbx
               	retq

<main>:
               	pushq	%rbx
               	movl	$0x7, %eax
               	movl	$0x1118, %ecx           # imm = 0x1118
               	movl	$0x2229, %edx           # imm = 0x2229
               	movl	$0x333a, %esi           # imm = 0x333A
               	movl	$0x444b, %edi           # imm = 0x444B
               	movl	$0x555c, %r8d           # imm = 0x555C
               	movl	$0x666d, %r9d           # imm = 0x666D
               	movl	$0x777e, %r10d          # imm = 0x777E
               	movl	$0x5, %r11d
               	leal	-0x1(%r11), %ebx
               	movq	%r10, %r11
               	shlq	%r11
               	addq	%r9, %r11
               	shlq	%r9
               	addq	%r8, %r9
               	shlq	%r8
               	addq	%rdi, %r8
               	shlq	%rdi
               	addq	%rsi, %rdi
               	shlq	%rsi
               	addq	%rdx, %rsi
               	shlq	%rdx
               	addq	%rcx, %rdx
               	shlq	%rcx
               	addq	%rax, %rcx
               	shlq	%rax
               	xorq	%r10, %rax
               	movq	%r11, %r10
               	movq	%rbx, %r11
               	leal	-0x1(%r11), %ebx
               	testl	%r11d, %r11d
               	jg	<addr>
               	addq	%rcx, %rax
               	addq	%rdx, %rax
               	addq	%rsi, %rax
               	addq	%rdi, %rax
               	addq	%r8, %rax
               	addq	%r9, %rax
               	addq	%r10, %rax
               	cmpq	$0x14ebf84, %rax        # imm = 0x14EBF84
               	je	<addr>
               	movl	$0x1, %eax
               	popq	%rbx
               	retq
               	xorl	%eax, %eax
               	popq	%rbx
               	retq
