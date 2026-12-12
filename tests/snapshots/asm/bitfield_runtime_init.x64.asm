
bitfield_runtime_init.x64:	file format elf64-x86-64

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

<build_packed>:
               	andq	$0xf, %rdi
               	andq	$0xf, %rsi
               	movq	%rsi, %rax
               	shlq	$0x4, %rax
               	orq	%rdi, %rax
               	movq	%rdx, %rcx
               	andq	$0x1f, %rcx
               	shlq	$0x8, %rcx
               	orq	%rcx, %rax
               	movl	%eax, %r8d
               	andl	$0xf, %r8d
               	xorl	%edi, %r8d
               	xorl	%ecx, %ecx
               	testl	%r8d, %r8d
               	jne	<addr>
               	movq	%rax, %rdi
               	sarq	$0x4, %rdi
               	andl	$0xf, %edi
               	cmpl	%esi, %edi
               	sete	%sil
               	movzbq	%sil, %rsi
               	testq	%rsi, %rsi
               	je	<addr>
               	sarq	$0x8, %rax
               	shlq	$0x3b, %rax
               	sarq	$0x3b, %rax
               	cmpl	%edx, %eax
               	sete	%al
               	movzbq	%al, %rax
               	movl	$0x1, %edx
               	testq	%rax, %rax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	retq
               	movq	%rcx, %rax
               	jmp	<addr>
               	movq	%rcx, %rsi
               	jmp	<addr>

<build_mixed>:
               	andq	$0xffff, %rdi           # imm = 0xFFFF
               	andq	$0x7, %rsi
               	movq	%rsi, %rax
               	shlq	$0x10, %rax
               	orq	%rdi, %rax
               	andq	$0x3ff, %rdx            # imm = 0x3FF
               	movq	%rdx, %rcx
               	shlq	$0x13, %rcx
               	orq	%rcx, %rax
               	movl	%eax, %ecx
               	andl	$0xffff, %ecx           # imm = 0xFFFF
               	cmpl	%edi, %ecx
               	sete	%dil
               	movzbq	%dil, %rdi
               	xorl	%ecx, %ecx
               	testq	%rdi, %rdi
               	je	<addr>
               	movq	%rax, %rdi
               	sarq	$0x10, %rdi
               	andl	$0x7, %edi
               	cmpl	%esi, %edi
               	sete	%sil
               	movzbq	%sil, %rsi
               	testq	%rsi, %rsi
               	je	<addr>
               	sarq	$0x13, %rax
               	cmpl	%edx, %eax
               	sete	%cl
               	movzbq	%cl, %rcx
               	xorl	%eax, %eax
               	movl	$0x1, %edx
               	testq	%rcx, %rcx
               	cmoveq	%rax, %rdx
               	movl	$0x1, %ecx
               	testq	%rdx, %rdx
               	cmovneq	%rcx, %rax
               	retq
               	movq	%rcx, %rsi
               	jmp	<addr>

<main>:
               	xorl	%eax, %eax
               	retq
