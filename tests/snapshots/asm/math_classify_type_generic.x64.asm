
math_classify_type_generic.x64:	file format elf64-x86-64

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
               	subq	$0x48, %rsp
               	movl	$0x400000, 0x10(%rsp)   # imm = 0x400000
               	movl	$0x800000, 0x18(%rsp)   # imm = 0x800000
               	movl	$0x7fc00000, 0x20(%rsp) # imm = 0x7FC00000
               	movl	$0x80000000, 0x28(%rsp) # imm = 0x80000000
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x30(%rsp)
               	movsd	<rip>, %xmm0
               	movsd	%xmm0, 0x38(%rsp)
               	movsd	0x38(%rsp), %xmm0
               	movq	%xmm0, %rax
               	shrq	$0x34, %rax
               	andl	$0x7ff, %eax            # imm = 0x7FF
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x1, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0x7ff, %eax            # imm = 0x7FF
               	je	<addr>
               	movsd	0x30(%rsp), %xmm0
               	movq	%xmm0, %rax
               	shrq	$0x34, %rax
               	andl	$0x7ff, %eax            # imm = 0x7FF
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x7f800000, 0x8(%rsp)  # imm = 0x7F800000
               	movl	0x8(%rsp), %eax
               	shrq	$0x17, %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x7fc00000, 0x8(%rsp)  # imm = 0x7FC00000
               	movl	0x8(%rsp), %eax
               	shrq	$0x17, %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x3f800000, 0x8(%rsp)  # imm = 0x3F800000
               	movl	0x8(%rsp), %eax
               	shrq	$0x17, %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x2, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0xff, %eax
               	je	<addr>
               	movss	0x18(%rsp), %xmm0
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	shrq	$0x17, %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	$0xff, %eax
               	je	<addr>
               	movss	0x10(%rsp), %xmm0
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	shrq	$0x17, %rax
               	andl	$0xff, %eax
               	testl	%eax, %eax
               	jne	<addr>
               	movss	0x10(%rsp), %xmm0
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	movq	%rax, %rcx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	andl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x2, %ecx
               	movl	$0x3, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	cmpl	$0x3, %eax
               	jne	<addr>
               	movss	0x10(%rsp), %xmm0
               	cvtss2sd	%xmm0, %xmm0
               	movq	%xmm0, %rax
               	shrq	$0x34, %rax
               	andl	$0x7ff, %eax            # imm = 0x7FF
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x3, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0x7ff, %eax            # imm = 0x7FF
               	je	<addr>
               	movsd	0x30(%rsp), %xmm0
               	movq	%xmm0, %rcx
               	movq	%rcx, %rax
               	shrq	$0x34, %rax
               	andl	$0x7ff, %eax            # imm = 0x7FF
               	movabsq	$0xfffffffffffff, %r11  # imm = 0xFFFFFFFFFFFFF
               	andq	%r11, %rcx
               	testl	%eax, %eax
               	jne	<addr>
               	movl	$0x2, %eax
               	movl	$0x3, %edx
               	testq	%rcx, %rcx
               	cmovneq	%rdx, %rax
               	cmpl	$0x3, %eax
               	jne	<addr>
               	movss	0x28(%rsp), %xmm0
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	movq	%rax, %rcx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	andl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x2, %ecx
               	movl	$0x3, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	cmpl	$0x2, %eax
               	je	<addr>
               	movl	$0x4, %eax
               	addq	$0x48, %rsp
               	retq
               	movss	0x20(%rsp), %xmm0
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	movq	%rax, %rcx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	andl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x2, %ecx
               	movl	$0x3, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	movss	0x20(%rsp), %xmm0
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	movq	%rax, %rcx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	andl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x2, %ecx
               	movl	$0x3, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	cmpl	$0x1, %eax
               	je	<addr>
               	movss	0x20(%rsp), %xmm0
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	movq	%rax, %rcx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	andl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x2, %ecx
               	movl	$0x3, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movss	0x10(%rsp), %xmm0
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	movq	%rax, %rcx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	andl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x2, %ecx
               	movl	$0x3, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	testl	%eax, %eax
               	je	<addr>
               	cmpl	$0x1, %eax
               	jne	<addr>
               	movl	$0x5, %eax
               	addq	$0x48, %rsp
               	retq
               	movss	0x28(%rsp), %xmm0
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	je	<addr>
               	movss	0x18(%rsp), %xmm0
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	movss	0x10(%rsp), %xmm0
               	vxorpd	<rip>, %xmm0, %xmm0
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	shrq	$0x1f, %rax
               	testl	%eax, %eax
               	je	<addr>
               	movss	0x20(%rsp), %xmm0
               	movss	%xmm0, 0x8(%rsp)
               	movl	0x8(%rsp), %eax
               	movq	%rax, %rcx
               	shrq	$0x17, %rcx
               	andl	$0xff, %ecx
               	andl	$0x7fffff, %eax         # imm = 0x7FFFFF
               	testl	%ecx, %ecx
               	jne	<addr>
               	movl	$0x2, %ecx
               	movl	$0x3, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	testl	%eax, %eax
               	jne	<addr>
               	movss	0x20(%rsp), %xmm0
               	ucomiss	<rip>, %xmm0
               	jnp	<addr>
               	movsd	0x38(%rsp), %xmm0
               	ucomisd	<rip>, %xmm0
               	jnp	<addr>
               	movl	$0x9, %eax
               	addq	$0x48, %rsp
               	retq
               	xorl	%eax, %eax
               	addq	$0x48, %rsp
               	retq
               	movl	$0x8, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x1, %ecx
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	jmp	<addr>
               	movl	$0x6, %eax
               	addq	$0x48, %rsp
               	retq
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x1, %ecx
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	jmp	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x1, %ecx
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	jmp	<addr>
               	movl	$0x4, %eax
               	jmp	<addr>
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x1, %ecx
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	jmp	<addr>
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x1, %ecx
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	jmp	<addr>
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x1, %ecx
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	jmp	<addr>
               	cmpl	$0x7ff, %eax            # imm = 0x7FF
               	jne	<addr>
               	movl	$0x1, %eax
               	xorl	%edx, %edx
               	testq	%rcx, %rcx
               	cmovneq	%rdx, %rax
               	jmp	<addr>
               	cmpl	$0xff, %ecx
               	jne	<addr>
               	movl	$0x1, %ecx
               	xorl	%edx, %edx
               	testl	%eax, %eax
               	movq	%rcx, %rax
               	cmovneq	%rdx, %rax
               	jmp	<addr>
               	cmpl	$0xff, %eax
               	je	<addr>
               	jmp	<addr>
               	cmpl	$0xff, %eax
               	je	<addr>
               	jmp	<addr>
               	cmpl	$0xff, %eax
               	je	<addr>
               	jmp	<addr>
               	cmpl	$0x7ff, %eax            # imm = 0x7FF
               	je	<addr>
               	jmp	<addr>
